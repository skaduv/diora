//! Cross-engine contract types for Diora.
//!
//! Per `docs/Diora_Product_Plan_v3.md` §5.5, `diora-contracts` sits at the root of the
//! workspace dependency graph and defines stable IDs, authoritative integer/rational time
//! and playback clocks, media asset and frame descriptors, recording session manifests,
//! immutable `RenderSnapshot`s, independent `AudioMixPlan`s, cache fingerprint inputs,
//! and export task events.
//!
//! This crate strictly excludes windowing (`winit`/`egui`), GPU (`wgpu`), media device,
//! FFmpeg, and OS capture bindings, and forbids `unsafe` code.

#![forbid(unsafe_code)]

pub mod audio;
pub mod cache;
pub mod error;
pub mod export;
pub mod ids;
pub mod media;
pub mod recording;
pub mod render;
pub mod time;

pub use audio::{AudioClipMixItem, AudioMixPlan, AudioTrackRole};
pub use cache::CacheFingerprintInput;
pub use error::{ContractValidationError, TimeError};
pub use export::{
    EncoderAvailability, ExportAudioConfig, ExportContainer, ExportFailureKind, ExportProfile,
    ExportProgress, ExportTaskEvent, ExportTaskRequest, VideoCodec, VideoEncoderBackend,
};
pub use ids::{
    ActorId, AssetId, BlueprintId, CONTRACT_SCHEMA_VERSION, CaptureSourceId, ClipId, ContentHash,
    DocumentRevision, ExportTaskId, FormatVersion, ProjectId, ProjectRelativePath,
    RecordingSessionId, TrackId, TransactionId,
};
pub use media::{
    AssetKind, AssetPathStatus, AssetStorageMode, AudioStreamInfo, ColorDescription, ColorMatrix,
    ColorPrimaries, ColorRange, Dimensions2D, FrameOwnership, FramePlaneLayout,
    FrameRequestPurpose, MediaAssetDescriptor, MediaFrameDescriptor, MediaFrameRequest,
    PixelFormat, ProxyAssetInfo, TransferCharacteristic, VideoStreamInfo,
};
pub use recording::{
    CaptureSourceKind, ClockMappingRecord, RECORDING_AUDIO_BIT_DEPTH, RECORDING_AUDIO_SAMPLE_RATE,
    RecordingAudioTrackRecord, RecordingSegmentRecord, RecordingSessionManifest,
    RecordingSourceDescriptor, RecordingState, RecordingTrackKind, SyncSegmentBoundary,
    VideoDropStats,
};
pub use render::{
    ActorRenderItem, ActorRenderPayload, AspectPreset, CameraActorSnapshot, CameraOpticsSnapshot,
    CameraSnapshot, ColorRgba, DeviceActorSnapshot, DeviceCategory, FlowActorSnapshot,
    FocusCueKind, FocusCueSnapshot, MaterialSnapshot, NormalizedRect, PickResult, QualityTier,
    RenderDiagnostics, RenderSnapshot, ScreenActorSnapshot, ScreenFitMode, SpatialCardSnapshot,
    SpatialEffectsSnapshot, SubtitleRenderItem, SubtitleTrackSlot, TextStyleSnapshot, Transform3D,
};
pub use time::{
    AudioClockState, AudioLatencySource, AudioPlaybackClock, FrameIndex, FrameRate, MediaDuration,
    MediaPts, MediaTimeRange, MonotonicTimestampNs, ProjectTime, RoundingMode, SampleIndex,
    SampleRate, Timebase, Timecode, TransportClockPolicy,
};
