use serde::{Deserialize, Serialize};

use crate::error::ContractValidationError;
use crate::ids::{AssetId, ContentHash, ProjectRelativePath};
use crate::time::{FrameRate, MediaDuration, MediaPts, SampleRate};

/// Kind of media or creative asset stored in or referenced by a `.diora` project (§2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetKind {
    Video,
    Audio,
    Image,
    Svg,
    ModelGltf,
    SubtitleSrt,
    Font,
}

/// How an asset's backing file is stored relative to the `.diora` project package (§2.3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetStorageMode {
    /// Copied or recorded inside the `.diora` package (lexically validated relative path).
    Managed { relative_path: ProjectRelativePath },
    /// Explicitly kept outside the `.diora` package by user choice.
    ExternalReference { path: String },
}

/// Availability status of an asset's backing file when opening or inspecting a project (§2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetPathStatus {
    Available,
    Missing,
    HashMismatch,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct RawDimensions2D {
    width: u32,
    height: u32,
}

/// Non-zero 2D pixel dimensions validated on construction and deserialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawDimensions2D")]
pub struct Dimensions2D {
    width: u32,
    height: u32,
}

impl Dimensions2D {
    /// 1920x1080 landscape Full HD.
    pub const HD_1080P: Self = Self {
        width: 1_920,
        height: 1_080,
    };

    /// 1080x1920 portrait Full HD (9:16).
    pub const PORTRAIT_1080P: Self = Self {
        width: 1_080,
        height: 1_920,
    };

    /// 1080x1080 square (1:1).
    pub const SQUARE_1080: Self = Self {
        width: 1_080,
        height: 1_080,
    };

    /// 3840x2160 landscape 4K UHD.
    pub const UHD_4K: Self = Self {
        width: 3_840,
        height: 2_160,
    };

    /// Creates validated non-zero dimensions.
    pub const fn new(width: u32, height: u32) -> Result<Self, ContractValidationError> {
        if width == 0 || height == 0 {
            return Err(ContractValidationError::InvalidDimensions { width, height });
        }
        Ok(Self { width, height })
    }

    /// Returns pixel width (`>= 1`).
    #[must_use]
    pub const fn width(self) -> u32 {
        self.width
    }

    /// Returns pixel height (`>= 1`).
    #[must_use]
    pub const fn height(self) -> u32 {
        self.height
    }

    /// Returns `true` if the asset reaches or exceeds 4K (3840x2160 in landscape or portrait)
    /// and therefore triggers automatic 1080p H.264 preview proxy generation (§6.5).
    #[must_use]
    pub const fn is_4k_or_above(self) -> bool {
        (self.width >= 3_840 && self.height >= 2_160)
            || (self.width >= 2_160 && self.height >= 3_840)
    }

    /// Scales `self` uniformly to fit inside `max_bounds` without cropping, stretching,
    /// or padding, aligning both output width and height downward to even pixel counts (`>= 2`)
    /// per Product Plan §6.5.
    ///
    /// Returns [`ContractValidationError::InvalidDimensions`] when either scaled axis floors
    /// below 2 pixels and therefore cannot satisfy even-pixel alignment without distorting
    /// the aspect ratio (for example, `3840x1` scaled into `1920x1080`).
    pub const fn fit_within_even(self, max_bounds: Self) -> Result<Self, ContractValidationError> {
        let (scaled_w, scaled_h) =
            if self.width <= max_bounds.width && self.height <= max_bounds.height {
                (self.width, self.height)
            } else {
                let w = self.width as u128;
                let h = self.height as u128;
                let max_w = max_bounds.width as u128;
                let max_h = max_bounds.height as u128;
                if w * max_h >= max_w * h {
                    let out_h = (h * max_w) / w;
                    (max_bounds.width, out_h as u32)
                } else {
                    let out_w = (w * max_h) / h;
                    (out_w as u32, max_bounds.height)
                }
            };

        let even_w = scaled_w & !1;
        let even_h = scaled_h & !1;
        Self::new(even_w, even_h)
    }
}

impl TryFrom<RawDimensions2D> for Dimensions2D {
    type Error = ContractValidationError;

    fn try_from(raw: RawDimensions2D) -> Result<Self, Self::Error> {
        Self::new(raw.width, raw.height)
    }
}

/// Color primaries metadata for decoded frames and export targets (§5.4, §6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorPrimaries {
    Bt709,
    Bt2020,
    Srgb,
    Unspecified,
}

/// YUV-to-RGB color matrix metadata (§5.5, §6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorMatrix {
    Bt709,
    Bt601,
    Bt2020Ncl,
    Identity,
    Unspecified,
}

/// Electro-optical transfer characteristic metadata (§6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransferCharacteristic {
    Bt709,
    Srgb,
    Linear,
    Unspecified,
}

/// Quantization range for video pixel samples (§6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColorRange {
    Limited,
    Full,
}

/// Complete colorimetry description attached to media assets, frames, and exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ColorDescription {
    pub primaries: ColorPrimaries,
    pub matrix: ColorMatrix,
    pub transfer: TransferCharacteristic,
    pub range: ColorRange,
}

impl ColorDescription {
    /// Baseline SDR Rec.709 limited-range color description per Product Plan §5.4.
    #[must_use]
    pub const fn sdr_rec709() -> Self {
        Self {
            primaries: ColorPrimaries::Bt709,
            matrix: ColorMatrix::Bt709,
            transfer: TransferCharacteristic::Bt709,
            range: ColorRange::Limited,
        }
    }

    /// Full-range sRGB color description for rasterized UI, PNG/JPEG/SVG, and text textures.
    #[must_use]
    pub const fn srgb_full() -> Self {
        Self {
            primaries: ColorPrimaries::Srgb,
            matrix: ColorMatrix::Identity,
            transfer: TransferCharacteristic::Srgb,
            range: ColorRange::Full,
        }
    }
}

/// Pixel format for cross-engine media frame descriptors (§5.5, §6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PixelFormat {
    /// Semi-planar 4:2:0 Y + interleaved UV; required V1 path for SDR capture & preview.
    Nv12,
    /// Planar 4:2:0 Y, U, V fallback.
    Yuv420p,
    /// Packed 8-bit linear RGBA.
    Rgba8Unorm,
    /// Packed 8-bit sRGB RGBA.
    Rgba8UnormSrgb,
    /// Packed 8-bit linear BGRA (common for OS screen capture frames).
    Bgra8Unorm,
    /// Packed 8-bit sRGB BGRA.
    Bgra8UnormSrgb,
}

impl PixelFormat {
    /// Expected plane count for this pixel format.
    #[must_use]
    pub const fn expected_plane_count(self) -> usize {
        match self {
            Self::Nv12 => 2,
            Self::Yuv420p => 3,
            Self::Rgba8Unorm | Self::Rgba8UnormSrgb | Self::Bgra8Unorm | Self::Bgra8UnormSrgb => 1,
        }
    }
}

/// Memory layout of a single plane in a `MediaFrameDescriptor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FramePlaneLayout {
    pub plane_index: u8,
    pub width: u32,
    pub height: u32,
    pub stride_bytes: u32,
    pub offset_bytes: u64,
}

/// Resource lifetime and backing-memory ownership model for a media frame (§5.5, §6.5).
///
/// Intentionally carries opaque numeric tokens rather than raw pointers or GPU handles so
/// `diora-contracts` stays free of GPU and OS media dependencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FrameOwnership {
    /// Self-contained CPU plane buffer owned by the receiver.
    OwnedCpuBuffer { byte_len: u64 },
    /// Bounded-queue lease owned by a media frame pool; must be returned after GPU upload.
    PooledCpuLease { pool_id: u64, lease_id: u64 },
    /// Platform-specific native GPU surface interop token (Windows D3D11 / macOS Metal),
    /// resolved strictly inside the platform media/render bridge.
    NativeGpuInteropToken { surface_token: u64 },
}

/// Cross-engine description of a single decoded or captured video frame (§5.5, §6.5).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MediaFrameDescriptor {
    pub asset_id: AssetId,
    pub pts: MediaPts,
    pub duration: Option<MediaDuration>,
    pub dimensions: Dimensions2D,
    pub pixel_format: PixelFormat,
    pub planes: Vec<FramePlaneLayout>,
    pub color: ColorDescription,
    pub ownership: FrameOwnership,
}

impl MediaFrameDescriptor {
    /// Validates that plane count, plane indices, dimensions, and minimum row strides match
    /// `pixel_format` and `dimensions`.
    pub fn validate(&self) -> Result<(), ContractValidationError> {
        let expected_planes = self.pixel_format.expected_plane_count();
        if self.planes.len() != expected_planes {
            return Err(ContractValidationError::InvalidPlaneLayout {
                reason: format!(
                    "{:?} requires {} planes, got {}",
                    self.pixel_format,
                    expected_planes,
                    self.planes.len()
                ),
            });
        }

        let w = self.dimensions.width();
        let h = self.dimensions.height();
        let chroma_w = w.div_ceil(2);
        let chroma_h = h.div_ceil(2);

        for (idx, plane) in self.planes.iter().enumerate() {
            if usize::from(plane.plane_index) != idx {
                return Err(ContractValidationError::InvalidPlaneLayout {
                    reason: format!(
                        "plane at position {idx} has mismatched plane_index {}",
                        plane.plane_index
                    ),
                });
            }

            let (exp_w, exp_h, min_stride) = match (self.pixel_format, idx) {
                (PixelFormat::Nv12, 0) => (w, h, w),
                (PixelFormat::Nv12, 1) => (chroma_w, chroma_h, chroma_w.saturating_mul(2)),
                (PixelFormat::Yuv420p, 0) => (w, h, w),
                (PixelFormat::Yuv420p, 1 | 2) => (chroma_w, chroma_h, chroma_w),
                (
                    PixelFormat::Rgba8Unorm
                    | PixelFormat::Rgba8UnormSrgb
                    | PixelFormat::Bgra8Unorm
                    | PixelFormat::Bgra8UnormSrgb,
                    0,
                ) => (w, h, w.saturating_mul(4)),
                _ => unreachable!("plane count already verified"),
            };

            if plane.width != exp_w || plane.height != exp_h {
                return Err(ContractValidationError::InvalidPlaneLayout {
                    reason: format!(
                        "plane {idx} expected {}x{}, got {}x{}",
                        exp_w, exp_h, plane.width, plane.height
                    ),
                });
            }

            if plane.stride_bytes < min_stride {
                return Err(ContractValidationError::InvalidPlaneLayout {
                    reason: format!(
                        "plane {idx} stride {} is smaller than minimum row size {}",
                        plane.stride_bytes, min_stride
                    ),
                });
            }
        }

        Ok(())
    }
}

/// Purpose for requesting a decoded media frame from `diora-media`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FrameRequestPurpose {
    Preview,
    Scrub,
    Export,
    Thumbnail,
}

/// Request sent from the composition/render engine to `diora-media` for a source frame (§5.5, §6.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MediaFrameRequest {
    pub asset_id: AssetId,
    pub source_pts: MediaPts,
    pub target_dimensions: Option<Dimensions2D>,
    pub prefer_proxy: bool,
    pub purpose: FrameRequestPurpose,
}

/// Video stream metadata attached to a `MediaAssetDescriptor`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VideoStreamInfo {
    pub dimensions: Dimensions2D,
    pub frame_rate: FrameRate,
    pub color: ColorDescription,
    pub codec_name: String,
    pub has_alpha: bool,
}

/// Audio stream metadata attached to a `MediaAssetDescriptor`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AudioStreamInfo {
    pub sample_rate: SampleRate,
    pub channels: u16,
    pub bit_depth: Option<u16>,
    pub codec_name: String,
}

/// Metadata linking an auto-generated 1080p preview proxy back to a 4K+ source asset (§6.5).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProxyAssetInfo {
    pub relative_cache_path: ProjectRelativePath,
    pub dimensions: Dimensions2D,
    pub source_content_hash: ContentHash,
    pub proxy_content_hash: ContentHash,
    pub frame_rate: FrameRate,
}

/// Metadata returned by `diora-media` to `diora-app` so `diora-app` can submit a
/// `RegisterAssets` command to `diora-document` (§5.5).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MediaAssetDescriptor {
    pub id: AssetId,
    pub kind: AssetKind,
    pub display_name: String,
    pub storage: AssetStorageMode,
    pub path_status: AssetPathStatus,
    pub content_hash: ContentHash,
    pub byte_size: u64,
    pub duration: Option<MediaDuration>,
    pub video: Option<VideoStreamInfo>,
    pub audio: Option<AudioStreamInfo>,
    pub proxy: Option<ProxyAssetInfo>,
}
