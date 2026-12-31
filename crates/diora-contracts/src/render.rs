use glam::{Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::ids::{ActorId, AssetId, DocumentRevision, FormatVersion, ProjectId};
use crate::media::{Dimensions2D, FrameRequestPurpose, MediaFrameRequest};
use crate::time::{MediaPts, ProjectTime};

/// 3D spatial transform using `glam` vector and quaternion types (§3.3, §5.2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform3D {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Transform3D {
    /// Identity transform at the origin with unit rotation and scale.
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    /// Computes the affine model matrix (`T * R * S`).
    #[must_use]
    pub fn to_mat4(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

impl Default for Transform3D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Linear RGBA color in working space (`[0.0, 1.0]` nominal range; emissive channels may exceed `1.0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorRgba {
    pub const TRANSPARENT: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);

    /// Creates a linear RGBA color.
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

/// Render quality tier separating interactive preview degradation from final export quality (§3.2, §3.3, §8.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QualityTier {
    PreviewLow,
    PreviewStandard,
    ExportFinal,
}

/// Fixed V1 output aspect ratio presets (§5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AspectPreset {
    Landscape16x9,
    Portrait9x16,
    Square1x1,
}

impl AspectPreset {
    /// Returns `true` if `dimensions` matches this preset's exact rational aspect ratio.
    #[must_use]
    pub const fn matches_dimensions(self, dimensions: Dimensions2D) -> bool {
        let w = dimensions.width() as u64;
        let h = dimensions.height() as u64;
        match self {
            Self::Landscape16x9 => w * 9 == h * 16,
            Self::Portrait9x16 => w * 16 == h * 9,
            Self::Square1x1 => w == h,
        }
    }
}

/// Normalized `[0.0, 1.0]` rectangle for screen crops and focus cue regions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NormalizedRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl NormalizedRect {
    /// Full uncropped surface (`0, 0, 1, 1`).
    pub const FULL: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };
}

impl Default for NormalizedRect {
    fn default() -> Self {
        Self::FULL
    }
}

/// Optional camera optical effects configured independently per quality tier (§3.3).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraOpticsSnapshot {
    pub depth_of_field_enabled: bool,
    pub focus_distance: f32,
    pub aperture_f_stop: f32,
    pub vignette_intensity: f32,
    pub motion_blur_enabled: bool,
    pub motion_blur_shutter_angle: f32,
    pub lens_texture_intensity: f32,
}

impl Default for CameraOpticsSnapshot {
    fn default() -> Self {
        Self {
            depth_of_field_enabled: false,
            focus_distance: 5.0,
            aperture_f_stop: 4.0,
            vignette_intensity: 0.0,
            motion_blur_enabled: false,
            motion_blur_shutter_angle: 180.0,
            lens_texture_intensity: 0.0,
        }
    }
}

/// Evaluated camera state for a single frame (§3.3, §6.4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraSnapshot {
    pub position: Vec3,
    /// Camera orientation stored as a unit quaternion (§3.3).
    pub orientation: Quat,
    pub look_at_target: Vec3,
    /// Screen-space framing target expressed as projection offset (§3.3).
    pub projection_offset: Vec2,
    pub focal_length_mm: f32,
    pub vertical_fov_radians: f32,
    pub roll_radians: f32,
    pub near_plane: f32,
    pub far_plane: f32,
    pub optics: CameraOpticsSnapshot,
}

/// Material parameters evaluated for an actor or spatial card surface (§3.2, §6.4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MaterialSnapshot {
    pub base_color: ColorRgba,
    pub emissive_color: ColorRgba,
    pub roughness: f32,
    pub metallic: f32,
    pub reflectivity: f32,
    pub opacity: f32,
}

impl Default for MaterialSnapshot {
    fn default() -> Self {
        Self {
            base_color: ColorRgba::WHITE,
            emissive_color: ColorRgba::TRANSPARENT,
            roughness: 0.5,
            metallic: 0.0,
            reflectivity: 0.1,
            opacity: 1.0,
        }
    }
}

/// Screen texture adaptation mode for `ScreenActor` (§3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScreenFitMode {
    Contain,
    Cover,
    Stretch,
}

/// Parametric hardware/window shell categories for `DeviceActor` (§3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceCategory {
    BrowserWindow,
    DesktopWindow,
    Laptop,
    Phone,
    Tablet,
}

/// Visual emphasis variants for `FocusCueActor` (§3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FocusCueKind {
    HighlightBox,
    DimMask,
    CursorHint,
    ClickRipple,
    CalloutLine,
}

/// Typography parameters for 3D spatial cards and subtitles (§3.2, §3.5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStyleSnapshot {
    pub font_family: String,
    pub font_size_px: f32,
    pub line_height: f32,
    pub text_color: ColorRgba,
    pub background_color: ColorRgba,
}

/// Evaluated parameters for `ScreenActor` (§3.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenActorSnapshot {
    pub asset_id: Option<AssetId>,
    pub source_pts: Option<MediaPts>,
    pub aspect_ratio: f32,
    pub crop: NormalizedRect,
    pub fit_mode: ScreenFitMode,
    pub corner_radius: f32,
    pub thickness: f32,
    pub border_width: f32,
    pub reflectivity: f32,
}

/// Evaluated parameters for independent `CameraActor` footage (§3.1, §3.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraActorSnapshot {
    pub asset_id: Option<AssetId>,
    pub source_pts: Option<MediaPts>,
    pub corner_radius: f32,
    pub depth_layer: i32,
}

/// Evaluated parameters for `DeviceActor` (§3.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceActorSnapshot {
    pub category: DeviceCategory,
    pub shell_size: Vec3,
    pub screen_aspect: f32,
    pub bezel_width: f32,
    pub corner_radius: f32,
    pub bound_screen_actor: Option<ActorId>,
}

/// Evaluated parameters for `SpatialCardActor` (§3.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialCardSnapshot {
    pub title: String,
    pub body: String,
    pub badge: Option<String>,
    pub width: f32,
    pub height: f32,
    pub target_dpi_scale: f32,
    pub text_style: TextStyleSnapshot,
    pub plate_material: MaterialSnapshot,
}

/// Evaluated parameters for `FocusCueActor` (§3.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FocusCueSnapshot {
    pub kind: FocusCueKind,
    pub target_actor: Option<ActorId>,
    pub region: NormalizedRect,
    pub accent_color: ColorRgba,
    pub intensity: f32,
}

/// Evaluated parameters for `FlowActor` (§3.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowActorSnapshot {
    pub from_actor: Option<ActorId>,
    pub to_actor: Option<ActorId>,
    pub control_points: Vec<Vec3>,
    pub stroke_width: f32,
    pub color: ColorRgba,
    pub arrow_head: bool,
    pub flow_phase: f32,
}

/// V1 built-in spatial actor render payloads (§3.2).
///
/// V2 `PluginActor` is intentionally excluded from V1 default contracts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ActorRenderPayload {
    Screen(ScreenActorSnapshot),
    Camera(CameraActorSnapshot),
    Device(DeviceActorSnapshot),
    SpatialCard(SpatialCardSnapshot),
    FocusCue(FocusCueSnapshot),
    Flow(FlowActorSnapshot),
}

/// Single evaluated actor entry inside a `RenderSnapshot`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActorRenderItem {
    pub actor_id: ActorId,
    pub visible: bool,
    pub emphasized: bool,
    pub opacity: f32,
    pub transform: Transform3D,
    pub material: MaterialSnapshot,
    pub payload: ActorRenderPayload,
}

/// Primary or secondary subtitle track slot (§3.4, §3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SubtitleTrackSlot {
    Primary,
    Secondary,
}

/// Evaluated subtitle overlay item at the snapshot's `ProjectTime` (§3.5, §6.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubtitleRenderItem {
    pub slot: SubtitleTrackSlot,
    pub text: String,
    pub style: TextStyleSnapshot,
    pub normalized_position: Vec2,
    pub safe_margin_px: f32,
}

/// Global stage background and lighting/effect parameters for a frame (§6.4).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpatialEffectsSnapshot {
    pub background_color: ColorRgba,
    pub ambient_intensity: f32,
    pub quality_tier: QualityTier,
}

/// Read-only evaluated scene snapshot produced by the Spatial Composition Engine and
/// consumed by `diora-render` (§5.5, §6.4).
///
/// Strictly excludes GPU handles and audio samples.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderSnapshot {
    pub schema_version: FormatVersion,
    pub project_id: ProjectId,
    pub document_revision: DocumentRevision,
    pub project_time: ProjectTime,
    pub output_pts: MediaPts,
    pub output_dimensions: Dimensions2D,
    pub aspect_preset: AspectPreset,
    pub camera: CameraSnapshot,
    pub actors: Vec<ActorRenderItem>,
    pub subtitles: Vec<SubtitleRenderItem>,
    pub effects: SpatialEffectsSnapshot,
}

impl RenderSnapshot {
    /// Collects the decoded media frame requests needed by `diora-render` to draw all visible
    /// `ScreenActor` and `CameraActor` items in this snapshot (§6.4).
    #[must_use]
    pub fn required_media_frames(
        &self,
        purpose: FrameRequestPurpose,
        prefer_proxy: bool,
    ) -> Vec<MediaFrameRequest> {
        let mut requests = Vec::new();
        for actor in &self.actors {
            if !actor.visible {
                continue;
            }
            let (asset_id, source_pts) = match &actor.payload {
                ActorRenderPayload::Screen(s) => (s.asset_id, s.source_pts),
                ActorRenderPayload::Camera(c) => (c.asset_id, c.source_pts),
                ActorRenderPayload::Device(_)
                | ActorRenderPayload::SpatialCard(_)
                | ActorRenderPayload::FocusCue(_)
                | ActorRenderPayload::Flow(_) => (None, None),
            };
            if let (Some(asset_id), Some(source_pts)) = (asset_id, source_pts) {
                requests.push(MediaFrameRequest {
                    asset_id,
                    source_pts,
                    target_dimensions: None,
                    prefer_proxy,
                    purpose,
                });
            }
        }
        requests
    }
}

/// Viewport hit-test result returned by `diora-render` to `diora-app` (§4.2, §5.5).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PickResult {
    pub actor_id: Option<ActorId>,
    pub world_position: Option<Vec3>,
    pub ray_distance: Option<f32>,
}

/// Per-frame diagnostic telemetry returned by `diora-render` to `diora-app` (§5.5, §6.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RenderDiagnostics {
    pub frame_time_us: u64,
    pub draw_calls: u32,
    pub missing_assets: Vec<AssetId>,
    pub quality_tier: QualityTier,
}
