//! Desktop rig editor: load/edit/save [`RigModel`](avatar_core::rig::RigModel) as JSON.

use std::fs;
use std::path::{Path, PathBuf};

use avatar_core::rig::{LayerRole, RigLayerId, RigModel};
use iced::widget::{
    button, column, pick_list, row, scrollable, text, text_input,
};
use iced::{Element, Fill, Length, Size, Task};

const DEMO_JSON: &str = include_str!("../assets/rig/demo.json");

fn main() -> iced::Result {
    iced::application(Editor::new, update, view)
        .title("Stream Avatar — Rig Editor")
        .window(iced::window::Settings {
            size: Size::new(920.0, 680.0),
            position: iced::window::Position::Centered,
            ..iced::window::Settings::default()
        })
        .run()
}

#[derive(Debug, Clone)]
enum Message {
    LayerSelected(usize),
    TxChanged(String),
    TyChanged(String),
    RotChanged(String),
    SxChanged(String),
    SyChanged(String),
    PxChanged(String),
    PyChanged(String),
    TextureChanged(String),
    ParentChanged(String),
    RoleSelected(RolePick),
    Open,
    Save,
    SaveAs,
    ResetDemo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RolePick(LayerRole);

impl std::fmt::Display for RolePick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(layer_role_label(self.0))
    }
}

fn all_role_picks() -> &'static [RolePick] {
    &[
        RolePick(LayerRole::Generic),
        RolePick(LayerRole::Base),
        RolePick(LayerRole::Head),
        RolePick(LayerRole::Eyes),
        RolePick(LayerRole::Mouth),
        RolePick(LayerRole::HairBack),
        RolePick(LayerRole::HairFront),
        RolePick(LayerRole::Accessory),
    ]
}

fn layer_role_label(role: LayerRole) -> &'static str {
    match role {
        LayerRole::Generic => "generic",
        LayerRole::Base => "base",
        LayerRole::Head => "head",
        LayerRole::Eyes => "eyes",
        LayerRole::Mouth => "mouth",
        LayerRole::HairBack => "hair_back",
        LayerRole::HairFront => "hair_front",
        LayerRole::Accessory => "accessory",
    }
}

struct InspectorScratch {
    tx: String,
    ty: String,
    rot_deg: String,
    sx: String,
    sy: String,
    px: String,
    py: String,
    texture: String,
    parent: String,
}

impl InspectorScratch {
    fn from_layer(layer: &avatar_core::rig::RigLayerDesc) -> Self {
        Self {
            tx: format_f32(layer.translation[0]),
            ty: format_f32(layer.translation[1]),
            rot_deg: format_f32(layer.rotation.to_degrees()),
            sx: format_f32(layer.scale[0]),
            sy: format_f32(layer.scale[1]),
            px: format_f32(layer.pivot[0]),
            py: format_f32(layer.pivot[1]),
            texture: layer.texture.clone(),
            parent: layer
                .parent
                .as_ref()
                .map(|p| p.0.clone())
                .unwrap_or_default(),
        }
    }
}

struct Editor {
    model: RigModel,
    selected_layer: usize,
    scratch: InspectorScratch,
    project_path: Option<PathBuf>,
    status: String,
}

impl Editor {
    fn new() -> Self {
        match Self::from_json(DEMO_JSON, None) {
            Ok(mut editor) => {
                editor.status = "Loaded embedded demo.".to_string();
                editor
            }
            Err(e) => Self {
                model: RigModel {
                    root: RigLayerId(String::new()),
                    layers: vec![],
                },
                selected_layer: 0,
                scratch: InspectorScratch {
                    tx: String::new(),
                    ty: String::new(),
                    rot_deg: String::new(),
                    sx: String::new(),
                    sy: String::new(),
                    px: String::new(),
                    py: String::new(),
                    texture: String::new(),
                    parent: String::new(),
                },
                project_path: None,
                status: format!("Failed to load embedded demo: {}", e),
            },
        }
    }

    fn from_json(raw: &str, path: Option<PathBuf>) -> Result<Self, String> {
        let model: RigModel = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut editor = Self {
            model,
            selected_layer: 0,
            scratch: InspectorScratch {
                tx: String::new(),
                ty: String::new(),
                rot_deg: String::new(),
                sx: String::new(),
                sy: String::new(),
                px: String::new(),
                py: String::new(),
                texture: String::new(),
                parent: String::new(),
            },
            project_path: path,
            status: String::new(),
        };
        editor.clamp_selection();
        editor.sync_scratch_from_layer();
        Ok(editor)
    }

    fn clamp_selection(&mut self) {
        if self.model.layers.is_empty() {
            self.selected_layer = 0;
            return;
        }
        if self.selected_layer >= self.model.layers.len() {
            self.selected_layer = self.model.layers.len() - 1;
        }
    }

    fn sync_scratch_from_layer(&mut self) {
        if let Some(layer) = self.model.layers.get(self.selected_layer) {
            self.scratch = InspectorScratch::from_layer(layer);
        }
    }

    fn is_root_layer(&self, index: usize) -> bool {
        self.model
            .layers
            .get(index)
            .is_some_and(|l| l.id == self.model.root)
    }

    fn try_apply_scratch(&mut self) {
        if self.model.layers.is_empty() {
            self.status = "No layers in model.".to_string();
            return;
        }
        let i = self.selected_layer;
        let is_root = self.is_root_layer(i);

        let tx = match parse_f32(&self.scratch.tx, "tx") {
            Ok(v) => v,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let ty = match parse_f32(&self.scratch.ty, "ty") {
            Ok(v) => v,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let rot_deg = match parse_f32(&self.scratch.rot_deg, "rot °") {
            Ok(v) => v,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let sx = match parse_f32(&self.scratch.sx, "sx") {
            Ok(v) => v,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let sy = match parse_f32(&self.scratch.sy, "sy") {
            Ok(v) => v,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let mut px = match parse_f32(&self.scratch.px, "pivot x") {
            Ok(v) => v,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let mut py = match parse_f32(&self.scratch.py, "pivot y") {
            Ok(v) => v,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        px = px.clamp(0.0, 1.0);
        py = py.clamp(0.0, 1.0);

        let parent = if is_root {
            None
        } else {
            match parse_parent(&self.scratch.parent) {
                Ok(p) => p,
                Err(e) => {
                    self.status = e;
                    return;
                }
            }
        };

        let layer = &mut self.model.layers[i];
        layer.translation = [tx, ty];
        layer.rotation = rot_deg.to_radians();
        layer.scale = [sx, sy];
        layer.pivot = [px, py];
        layer.texture = self.scratch.texture.clone();
        layer.parent = parent;
        self.status.clear();
    }
}

fn format_f32(v: f32) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{:.4}", v)
    }
}

fn parse_f32(s: &str, label: &str) -> Result<f32, String> {
    let v: f32 = s
        .trim()
        .parse()
        .map_err(|_| format!("Invalid {}: {:?}", label, s.trim()))?;
    if !v.is_finite() {
        return Err(format!("{} must be finite", label));
    }
    Ok(v)
}

fn parse_parent(raw: &str) -> Result<Option<RigLayerId>, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("Parent id is required for non-root layers.".to_string());
    }
    Ok(Some(RigLayerId(t.to_string())))
}

fn save_model(path: &Path, model: &RigModel) -> Result<(), String> {
    let json = serde_json::to_string_pretty(model).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

fn update(editor: &mut Editor, message: Message) -> Task<Message> {
    match message {
        Message::LayerSelected(i) => {
            editor.selected_layer = i;
            editor.sync_scratch_from_layer();
            editor.status.clear();
        }
        Message::TxChanged(s) => {
            editor.scratch.tx = s;
            editor.try_apply_scratch();
        }
        Message::TyChanged(s) => {
            editor.scratch.ty = s;
            editor.try_apply_scratch();
        }
        Message::RotChanged(s) => {
            editor.scratch.rot_deg = s;
            editor.try_apply_scratch();
        }
        Message::SxChanged(s) => {
            editor.scratch.sx = s;
            editor.try_apply_scratch();
        }
        Message::SyChanged(s) => {
            editor.scratch.sy = s;
            editor.try_apply_scratch();
        }
        Message::PxChanged(s) => {
            editor.scratch.px = s;
            editor.try_apply_scratch();
        }
        Message::PyChanged(s) => {
            editor.scratch.py = s;
            editor.try_apply_scratch();
        }
        Message::TextureChanged(s) => {
            editor.scratch.texture = s;
            editor.try_apply_scratch();
        }
        Message::ParentChanged(s) => {
            editor.scratch.parent = s;
            editor.try_apply_scratch();
        }
        Message::RoleSelected(RolePick(role)) => {
            if let Some(layer) = editor.model.layers.get_mut(editor.selected_layer) {
                layer.role = role;
            }
            editor.status.clear();
        }
        Message::Open => {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Rig JSON", &["json"])
                .pick_file()
            {
                match fs::read_to_string(&path) {
                    Ok(raw) => match Editor::from_json(&raw, Some(path.clone())) {
                        Ok(mut next) => {
                            next.status = format!("Opened {}", path.display());
                            *editor = next;
                        }
                        Err(e) => editor.status = format!("Parse error: {}", e),
                    },
                    Err(e) => editor.status = format!("Read error: {}", e),
                }
            }
        }
        Message::Save => {
            if let Some(path) = editor.project_path.clone() {
                match save_model(&path, &editor.model) {
                    Ok(()) => editor.status = format!("Saved {}", path.display()),
                    Err(e) => editor.status = format!("Save failed: {}", e),
                }
            } else if let Some(path) = rfd::FileDialog::new()
                .add_filter("Rig JSON", &["json"])
                .set_file_name("rig.json")
                .save_file()
            {
                match save_model(&path, &editor.model) {
                    Ok(()) => {
                        editor.project_path = Some(path.clone());
                        editor.status = format!("Saved {}", path.display());
                    }
                    Err(e) => editor.status = format!("Save failed: {}", e),
                }
            }
        }
        Message::SaveAs => {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Rig JSON", &["json"])
                .set_file_name(
                    editor
                        .project_path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        .unwrap_or("rig.json"),
                )
                .save_file()
            {
                match save_model(&path, &editor.model) {
                    Ok(()) => {
                        editor.project_path = Some(path.clone());
                        editor.status = format!("Saved {}", path.display());
                    }
                    Err(e) => editor.status = format!("Save failed: {}", e),
                }
            }
        }
        Message::ResetDemo => {
            match Editor::from_json(DEMO_JSON, None) {
                Ok(mut next) => {
                    next.status = "Reloaded embedded demo.".to_string();
                    *editor = next;
                }
                Err(e) => editor.status = format!("Demo reload failed: {}", e),
            }
        }
    }
    Task::none()
}

fn view(editor: &Editor) -> Element<'_, Message> {
    let toolbar = row![
        button("Open").on_press(Message::Open),
        button("Save").on_press(Message::Save),
        button("Save As…").on_press(Message::SaveAs),
        button("Reset to demo").on_press(Message::ResetDemo),
    ]
    .spacing(8);

    let layer_panel: Element<'_, Message> = if editor.model.layers.is_empty() {
        text("No layers").into()
    } else {
        let mut col = column![text("Layers").size(16)].spacing(6);
        for (i, layer) in editor.model.layers.iter().enumerate() {
            let mut lbl = layer.id.0.clone();
            if i == editor.selected_layer {
                lbl = format!("▸ {}", lbl);
            }
            col = col.push(
                button(text(lbl))
                    .width(Length::Fill)
                    .on_press(Message::LayerSelected(i)),
            );
        }
        scrollable(col).width(Length::Fixed(220.0)).into()
    };

    let inspector: Element<'_, Message> = if editor.model.layers.is_empty() {
        text("Load a rig or fix the embedded demo.").into()
    } else {
        let layer = &editor.model.layers[editor.selected_layer];
        let is_root = editor.is_root_layer(editor.selected_layer);
        let role_pick = pick_list(
            all_role_picks(),
            Some(RolePick(layer.role)),
            Message::RoleSelected,
        );

        let parent_field: Element<'_, Message> = if is_root {
            text("Parent: — (root layer)").into()
        } else {
            column![
                text("Parent id"),
                text_input("parent layer id", &editor.scratch.parent)
                    .on_input(Message::ParentChanged),
            ]
            .spacing(4)
            .into()
        };

        scrollable(
            column![
                text("Inspector").size(16),
                text(format!("Layer id: {}", layer.id.0)),
                parent_field,
                text("Texture path"),
                text_input("textures/….png", &editor.scratch.texture)
                    .on_input(Message::TextureChanged),
                text("Role"),
                role_pick,
                text("Transform"),
                row![
                    column![
                        text("tx"),
                        text_input("0", &editor.scratch.tx).on_input(Message::TxChanged),
                    ]
                    .spacing(4),
                    column![
                        text("ty"),
                        text_input("0", &editor.scratch.ty).on_input(Message::TyChanged),
                    ]
                    .spacing(4),
                ]
                .spacing(12),
                row![
                    column![
                        text("rot °"),
                        text_input("0", &editor.scratch.rot_deg).on_input(Message::RotChanged),
                    ]
                    .spacing(4),
                ],
                row![
                    column![
                        text("sx"),
                        text_input("1", &editor.scratch.sx).on_input(Message::SxChanged),
                    ]
                    .spacing(4),
                    column![
                        text("sy"),
                        text_input("1", &editor.scratch.sy).on_input(Message::SyChanged),
                    ]
                    .spacing(4),
                ]
                .spacing(12),
                text("Pivot (0–1)"),
                row![
                    column![
                        text("px"),
                        text_input("0.5", &editor.scratch.px).on_input(Message::PxChanged),
                    ]
                    .spacing(4),
                    column![
                        text("py"),
                        text_input("0.5", &editor.scratch.py).on_input(Message::PyChanged),
                    ]
                    .spacing(4),
                ]
                .spacing(12),
            ]
            .spacing(8),
        )
        .width(Fill)
        .into()
    };

    let status_text = if editor.status.is_empty() {
        text("").size(14)
    } else {
        text(&editor.status).size(14)
    };

    column![
        toolbar,
        row![layer_panel, inspector].spacing(16).height(Fill),
        status_text,
    ]
    .spacing(12)
    .padding(16)
    .into()
}
