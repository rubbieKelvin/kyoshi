//! PNG decoding helpers used by the dropped-files pipeline.
//!
//! Splitting decode from upload keeps the panels pure UI: they only choose
//! when to call us. We always return a [`DecodedDrop`] with the egui-side
//! [`DroppedAsset`] (so the asset list renders even when decoding failed) plus
//! an optional shared RGBA buffer the GPU bridge can also consume.

use std::path::Path;
use std::sync::Arc;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::ImageReader;

use crate::editor_session::DroppedAsset;

/// Outcome of attempting to decode a single dropped PNG.
///
/// `asset` is always populated (with an error `status` and `texture: None` on
/// failure) so the asset panel can list everything the user dropped. `rgba`
/// is only `Some` on success; the caller can hand it to the GPU bridge.
pub struct DecodedDrop {
    /// Metadata + optional egui texture for the asset panel.
    pub asset: DroppedAsset,
    /// Tightly packed RGBA8 pixels, top-left origin. `None` when decode failed.
    pub rgba: Option<Arc<Vec<u8>>>,
}

/// Decode a PNG byte slice and upload to egui as a texture; the returned
/// `DecodedDrop` carries both the egui-side `DroppedAsset` and (on success)
/// the raw RGBA bytes so the GPU bridge can upload its own copy.
pub fn load_png_bytes(ctx: &Context, label: &str, bytes: &[u8]) -> DecodedDrop {
    let cursor = std::io::Cursor::new(bytes);
    let reader = match ImageReader::new(cursor).with_guessed_format() {
        Ok(reader) => reader,
        Err(error) => {
            return DecodedDrop {
                asset: failed_asset(label, format!("could not detect image format: {error}")),
                rgba: None,
            };
        }
    };

    let decoded_image = match reader.decode() {
        Ok(image) => image,
        Err(error) => {
            return DecodedDrop {
                asset: failed_asset(label, format!("decode failed: {error}")),
                rgba: None,
            };
        }
    };

    let rgba_image = decoded_image.to_rgba8();
    let (width_pixels, height_pixels) = rgba_image.dimensions();
    if width_pixels == 0 || height_pixels == 0 {
        return DecodedDrop {
            asset: failed_asset(label, "image has zero size".to_string()),
            rgba: None,
        };
    }

    let rgba_bytes = Arc::new(rgba_image.into_raw());

    let color_image = ColorImage::from_rgba_unmultiplied(
        [width_pixels as usize, height_pixels as usize],
        &rgba_bytes,
    );
    let texture_handle: TextureHandle = ctx.load_texture(
        format!("kyoshi-asset:{label}"),
        color_image,
        TextureOptions::LINEAR,
    );

    return DecodedDrop {
        asset: DroppedAsset {
            label: label.to_string(),
            width: width_pixels,
            height: height_pixels,
            texture: Some(texture_handle),
            status: format!("{width_pixels}x{height_pixels} loaded"),
        },
        rgba: Some(rgba_bytes),
    };
}

/// Convenience wrapper that reads a PNG from disk.
///
/// Used on native targets where egui exposes the file `path` on dropped files;
/// on wasm the byte slice path is taken directly.
pub fn load_png_path(ctx: &Context, path: &Path) -> DecodedDrop {
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("<unnamed>")
        .to_string();

    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return DecodedDrop {
                asset: failed_asset(&label, format!("read failed: {error}")),
                rgba: None,
            };
        }
    };

    return load_png_bytes(ctx, &label, &bytes);
}

/// Build a stub [`DroppedAsset`] for a load failure so the asset list still
/// shows what the user dropped along with a human-readable reason.
fn failed_asset(label: &str, status: String) -> DroppedAsset {
    return DroppedAsset {
        label: label.to_string(),
        width: 0,
        height: 0,
        texture: None,
        status,
    };
}
