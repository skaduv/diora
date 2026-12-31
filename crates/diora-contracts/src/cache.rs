use serde::{Deserialize, Serialize};

use crate::export::ExportProfile;
use crate::ids::{AssetId, ContentHash, DocumentRevision};
use crate::media::{ColorDescription, Dimensions2D};
use crate::render::QualityTier;
use crate::time::FrameRate;

/// Input tuple for deterministic rebuildable cache fingerprinting (§6.5).
///
/// Covers project object revision, asset content hashes, fonts, shaders, plugin versions
/// (empty in V1), resolution, frame rate, color settings, render quality, and optional
/// export encoding parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CacheFingerprintInput {
    pub document_revision: DocumentRevision,
    pub asset_hashes: Vec<(AssetId, ContentHash)>,
    pub font_hashes: Vec<ContentHash>,
    pub shader_hashes: Vec<ContentHash>,
    /// Always empty in V1; reserved for V2 WASM plugin ABI/version invalidation.
    pub plugin_versions: Vec<String>,
    pub dimensions: Dimensions2D,
    pub frame_rate: FrameRate,
    pub color: ColorDescription,
    pub quality_tier: QualityTier,
    pub export_profile: Option<ExportProfile>,
}
