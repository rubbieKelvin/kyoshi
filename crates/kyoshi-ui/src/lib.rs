//! Kyoshi editor shell.
//!
//! Owns the [`KyoshiApp`] (the [`eframe::App`] implementation) plus the small
//! component modules that draw each panel of the workspace. Layout intent is a
//! Rerun-style five-region tool window (top bar, left hierarchy, right
//! inspector, bottom tabbed panel, central viewport) driven by stock egui
//! panels and a small set of reusable primitives in [`crate::ui`].

pub mod asset_loader;
pub mod editor_session;
pub mod panels;
pub mod theme;
pub mod ui;
pub mod viewport_gpu;

use egui::{CentralPanel, Context, Panel};

use crate::asset_loader::DecodedDrop;
use crate::editor_session::{DroppedAsset, EditorSession, LogLevel};
use crate::viewport_gpu::ViewportGpuBridge;

/// Default pixel widths for the side bars; the central viewport gets the rest.
const LEFT_PANEL_DEFAULT_WIDTH: f32 = 240.0;
/// Default pixel width for the right (inspector) side bar.
const RIGHT_PANEL_DEFAULT_WIDTH: f32 = 320.0;
/// Default pixel height for the bottom tabbed panel.
const BOTTOM_PANEL_DEFAULT_HEIGHT: f32 = 280.0;

/// Top-level eframe application that wires panels around an [`EditorSession`].
pub struct KyoshiApp {
    /// Editor-wide state (rig, animation, physics, selection, dropped assets,
    /// log buffer, panel tab state).
    session: EditorSession,
    /// GPU canvas bridge; populated when the host runs on the wgpu backend.
    /// `None` means we fall back to the CPU placeholder canvas.
    viewport_gpu: Option<ViewportGpuBridge>,
}

impl KyoshiApp {
    /// Builds the app from the eframe creation context. Installs the dark
    /// theme into the shared egui context, attaches the wgpu render snapshot
    /// to the engine session, and registers the viewport canvas pipeline.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);

        let mut session = EditorSession::new();
        let viewport_gpu = match cc.wgpu_render_state.as_ref() {
            Some(render_state) => {
                session.render_state.attach_from_wgpu(
                    render_state.device.clone(),
                    render_state.queue.clone(),
                    render_state.target_format,
                );
                Some(ViewportGpuBridge::from_render_state(render_state))
            }
            None => {
                log::warn!(
                    "kyoshi-ui: eframe is not running on the wgpu backend; \
                     viewport will use the CPU placeholder",
                );
                None
            }
        };

        return Self {
            session,
            viewport_gpu,
        };
    }
}

impl eframe::App for KyoshiApp {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Panels in egui 0.34 must be parented to a Ui via show_inside; the App::ui
        // entry point hands us the root Ui that fills the viewport.
        ingest_dropped_files(
            &root.ctx().clone(),
            &mut self.session,
            self.viewport_gpu.as_ref(),
        );

        Panel::top("kyoshi-top-bar")
            .resizable(false)
            .show_inside(root, |panel_ui| {
                panels::top_bar::show(panel_ui, &mut self.session);
            });

        Panel::bottom("kyoshi-bottom")
            .resizable(true)
            .default_size(BOTTOM_PANEL_DEFAULT_HEIGHT)
            .min_size(BOTTOM_PANEL_DEFAULT_HEIGHT)
            .max_size(BOTTOM_PANEL_DEFAULT_HEIGHT + 100.)
            .show_inside(root, |panel_ui| {
                panels::bottom::show(panel_ui, &mut self.session);
            });

        Panel::left("kyoshi-hierarchy")
            .resizable(true)
            .default_size(LEFT_PANEL_DEFAULT_WIDTH)
            .min_size(LEFT_PANEL_DEFAULT_WIDTH)
            .max_size(LEFT_PANEL_DEFAULT_WIDTH + 100.)
            .show_inside(root, |panel_ui| {
                panels::hierarchy::show(panel_ui, &mut self.session);
            });

        Panel::right("kyoshi-inspector")
            .resizable(true)
            .default_size(RIGHT_PANEL_DEFAULT_WIDTH)
            .min_size(RIGHT_PANEL_DEFAULT_WIDTH)
            .max_size(RIGHT_PANEL_DEFAULT_WIDTH + 100.)
            .show_inside(root, |panel_ui| {
                panels::inspector::show(panel_ui, &mut self.session);
            });

        // Central panel must be added last so the side bars get their share first.
        CentralPanel::default().show_inside(root, |panel_ui| {
            panels::viewport::show(panel_ui, &mut self.session, self.viewport_gpu.as_ref());
        });
    }
}

/// Reads dropped files from `egui` raw input, forwards PNGs to the asset
/// loader, then mirrors the decoded RGBA into the GPU bridge so the viewport
/// preview updates on the very next frame.
///
/// On native builds egui exposes a file path; on wasm only `bytes` are
/// populated. We handle both. Anything that fails to decode still produces a
/// stub entry plus an entry in the editor log so the user gets feedback.
fn ingest_dropped_files(
    ctx: &Context,
    session: &mut EditorSession,
    viewport_gpu: Option<&ViewportGpuBridge>,
) {
    let dropped_files = ctx.input(|input_state| input_state.raw.dropped_files.clone());
    if dropped_files.is_empty() {
        return;
    }

    for dropped_file in dropped_files {
        if !looks_like_png(&dropped_file) {
            session.push_log(
                LogLevel::Warn,
                format!("ignored non-PNG drop: {}", dropped_file.name),
            );
            continue;
        }

        let decoded = if let Some(file_path) = dropped_file.path.as_ref() {
            asset_loader::load_png_path(ctx, file_path)
        } else if dropped_file
            .bytes
            .as_ref()
            .map(|bytes| !bytes.is_empty())
            .unwrap_or(false)
        {
            let label = if dropped_file.name.is_empty() {
                "<dropped>".to_string()
            } else {
                dropped_file.name.clone()
            };
            asset_loader::load_png_bytes(
                ctx,
                &label,
                dropped_file
                    .bytes
                    .as_ref()
                    .expect("checked non-empty above"),
            )
        } else {
            // No path and no bytes available - record what we know.
            DecodedDrop {
                asset: DroppedAsset {
                    label: dropped_file.name.clone(),
                    width: 0,
                    height: 0,
                    texture: None,
                    status: "no path or bytes available".to_string(),
                },
                rgba: None,
            }
        };

        let DecodedDrop { asset, rgba } = decoded;

        if asset.texture.is_none() {
            session.push_log(
                LogLevel::Error,
                format!("failed to load '{}': {}", asset.label, asset.status),
            );
        } else {
            session.push_log(
                LogLevel::Info,
                format!("loaded '{}' ({})", asset.label, asset.status),
            );
            if let (Some(bridge), Some(rgba_bytes)) = (viewport_gpu, rgba) {
                bridge.update_preview_rgba(rgba_bytes, asset.width, asset.height);
            }
        }
        session.dropped_assets.push(asset);
    }
}

/// Best-effort filter: checks the file name and mime hint for PNG.
fn looks_like_png(dropped_file: &egui::DroppedFile) -> bool {
    if dropped_file.mime.eq_ignore_ascii_case("image/png") {
        return true;
    }
    let label_lowercase = dropped_file
        .path
        .as_ref()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| dropped_file.name.to_ascii_lowercase());
    return label_lowercase.ends_with(".png");
}
