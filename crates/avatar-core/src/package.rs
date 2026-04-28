//! `.rsav` packaging — manifest and errors (archive layout TBD).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::rig::RigModel;

pub const MANIFEST_FILE: &str = "manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageManifest {
    pub format_version: u32,
    pub name: String,
    pub rig: RigModel,
}

#[derive(Debug, Error)]
pub enum PackageError {
    #[error("unsupported .rsav format version: {0}")]
    UnsupportedVersion(u32),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Placeholder until zip unpack is implemented.
pub fn load_manifest_from_json(path: impl Into<PathBuf>) -> Result<PackageManifest, PackageError> {
    let text = std::fs::read_to_string(path.into())?;
    let m: PackageManifest = serde_json::from_str(&text)?;
    if m.format_version != 1 {
        return Err(PackageError::UnsupportedVersion(m.format_version));
    }
    return Ok(m);
}
