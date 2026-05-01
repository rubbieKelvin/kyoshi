//! PNG decoding helpers used by the dropped-files pipeline.
//!
//! Splitting this out keeps the panels pure UI: they only choose when to call
//! us. The functions here always return a [`crate::editor_session::DroppedAsset`]
//! so the caller can show feedback even when decoding fails.

use std::path::Path;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::ImageReader;

use crate::editor_session::DroppedAsset;

/// Decodes a PNG byte slice and uploads it to egui as a texture.
///
/// On any failure (decoding error, zero-sized image) returns a [`DroppedAsset`]
/// with `texture: None` and a human-readable `status` describing what happened
/// so the viewport panel can surface it.
pub fn load_png_bytes(ctx: &Context, label: &str, bytes: &[u8]) -> DroppedAsset {
    let cursor = std::io::Cursor::new(bytes);
    let reader = match ImageReader::new(cursor).with_guessed_format() {
        Ok(reader) => reader,
        Err(error) => {
            return DroppedAsset {
                label: label.to_string(),
                width: 0,
                height: 0,
                texture: None,
                status: format!("could not detect image format: {error}"),
            };
        }
    };

    let decoded_image = match reader.decode() {
        Ok(image) => image,
        Err(error) => {
            return DroppedAsset {
                label: label.to_string(),
                width: 0,
                height: 0,
                texture: None,
                status: format!("decode failed: {error}"),
            };
        }
    };

    let rgba_image = decoded_image.to_rgba8();
    let (width_pixels, height_pixels) = rgba_image.dimensions();
    if width_pixels == 0 || height_pixels == 0 {
        return DroppedAsset {
            label: label.to_string(),
            width: 0,
            height: 0,
            texture: None,
            status: "image has zero size".to_string(),
        };
    }

    let color_image = ColorImage::from_rgba_unmultiplied(
        [width_pixels as usize, height_pixels as usize],
        rgba_image.as_raw(),
    );

    let texture_handle: TextureHandle = ctx.load_texture(
        format!("kyoshi-asset:{label}"),
        color_image,
        TextureOptions::LINEAR,
    );

    return DroppedAsset {
        label: label.to_string(),
        width: width_pixels,
        height: height_pixels,
        texture: Some(texture_handle),
        status: format!("{width_pixels}x{height_pixels} loaded"),
    };
}

/// Convenience wrapper that reads a PNG from disk.
///
/// Used on native targets where egui exposes the file `path` on dropped files;
/// on wasm the byte slice path is taken directly.
pub fn load_png_path(ctx: &Context, path: &Path) -> DroppedAsset {
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("<unnamed>")
        .to_string();

    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return DroppedAsset {
                label,
                width: 0,
                height: 0,
                texture: None,
                status: format!("read failed: {error}"),
            };
        }
    };

    return load_png_bytes(ctx, &label, &bytes);
}
