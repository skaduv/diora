use serde::{Deserialize, Serialize};

use crate::audio::AudioMixPlan;
use crate::error::ContractValidationError;
use crate::ids::{DocumentRevision, ExportTaskId, ProjectId};
use crate::media::{ColorDescription, Dimensions2D};
use crate::render::AspectPreset;
use crate::time::{FrameRate, MediaPts, ProjectTime, SampleRate};

/// Output media container formats supported in V1 (§5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExportContainer {
    Mp4,
    Mov,
}

/// Output video codecs supported in V1 (§5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VideoCodec {
    H264,
    Hevc,
    ProRes4444,
}

/// Legal V1 encoder backends permitted by the LGPL FFmpeg policy (§5.4).
///
/// GPL/nonfree software encoders (`libx264`, `libx265`) are explicitly prohibited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VideoEncoderBackend {
    HardwareVideoToolbox,
    HardwareMediaFoundation,
    HardwareNvenc,
    SoftwareOpenH264,
    SoftwareProResKs,
}

/// Runtime probe result indicating whether an export codec can be offered in the UI (§5.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EncoderAvailability {
    Available { backend: VideoEncoderBackend },
    Unavailable { reason: String },
}

/// Output audio encoding parameters for an export profile.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExportAudioConfig {
    pub sample_rate: SampleRate,
    pub channels: u16,
    pub bitrate_kbps: Option<u32>,
    pub codec_name: String,
}

impl ExportAudioConfig {
    /// Standard stereo 48 kHz AAC audio configuration for MP4 exports.
    #[must_use]
    pub fn aac_stereo_48khz() -> Self {
        Self {
            sample_rate: SampleRate::HZ_48000,
            channels: 2,
            bitrate_kbps: Some(192),
            codec_name: String::from("aac"),
        }
    }

    /// Uncompressed stereo 48 kHz 24-bit PCM audio configuration for ProRes MOV exports.
    #[must_use]
    pub fn pcm_s24le_stereo_48khz() -> Self {
        Self {
            sample_rate: SampleRate::HZ_48000,
            channels: 2,
            bitrate_kbps: None,
            codec_name: String::from("pcm_s24le"),
        }
    }
}

/// Validated export encoding and delivery configuration (§5.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExportProfile {
    pub container: ExportContainer,
    pub video_codec: VideoCodec,
    pub dimensions: Dimensions2D,
    pub aspect_preset: AspectPreset,
    pub frame_rate: FrameRate,
    pub color: ColorDescription,
    pub include_alpha: bool,
    pub audio: ExportAudioConfig,
}

impl ExportProfile {
    /// Standard 1080p SDR Rec.709 H.264 MP4 preset (§5.4, §8.2).
    #[must_use]
    pub fn hd_1080p_h264(frame_rate: FrameRate) -> Self {
        Self {
            container: ExportContainer::Mp4,
            video_codec: VideoCodec::H264,
            dimensions: Dimensions2D::HD_1080P,
            aspect_preset: AspectPreset::Landscape16x9,
            frame_rate,
            color: ColorDescription::sdr_rec709(),
            include_alpha: false,
            audio: ExportAudioConfig::aac_stereo_48khz(),
        }
    }

    /// Validates container, codec, alpha channel, aspect ratio, dimension parity, and audio
    /// constraints per Product Plan §5.4.
    pub fn validate(&self) -> Result<(), ContractValidationError> {
        if !self.aspect_preset.matches_dimensions(self.dimensions) {
            return Err(ContractValidationError::InvalidExportProfile {
                reason: format!(
                    "dimensions {}x{} do not match aspect preset {:?}",
                    self.dimensions.width(),
                    self.dimensions.height(),
                    self.aspect_preset
                ),
            });
        }

        match (self.video_codec, self.container) {
            (VideoCodec::H264 | VideoCodec::Hevc, ExportContainer::Mp4) => {
                if self.include_alpha {
                    return Err(ContractValidationError::InvalidExportProfile {
                        reason: format!(
                            "{:?} in MP4 does not support alpha channel output; use ProRes4444 MOV",
                            self.video_codec
                        ),
                    });
                }
                if !self.dimensions.width().is_multiple_of(2)
                    || !self.dimensions.height().is_multiple_of(2)
                {
                    return Err(ContractValidationError::InvalidExportProfile {
                        reason: format!(
                            "{:?} requires even dimensions, got {}x{}",
                            self.video_codec,
                            self.dimensions.width(),
                            self.dimensions.height()
                        ),
                    });
                }
            }
            (VideoCodec::ProRes4444, ExportContainer::Mov) => {}
            (codec, container) => {
                return Err(ContractValidationError::InvalidExportProfile {
                    reason: format!(
                        "codec {codec:?} is not paired with container {container:?} in V1"
                    ),
                });
            }
        }

        if self.audio.channels == 0 {
            return Err(ContractValidationError::InvalidExportProfile {
                reason: String::from("export audio channels must be greater than zero"),
            });
        }
        if self.audio.codec_name.trim().is_empty() {
            return Err(ContractValidationError::InvalidExportProfile {
                reason: String::from("export audio codec_name must not be empty"),
            });
        }

        Ok(())
    }
}

/// Request submitted to `diora-media` to execute an offline render & mux job (§5.5, §6.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportTaskRequest {
    pub task_id: ExportTaskId,
    pub project_id: ProjectId,
    pub document_revision: DocumentRevision,
    pub output_path: String,
    pub range_start: ProjectTime,
    pub total_frames: u64,
    pub profile: ExportProfile,
    pub audio_mix_plan: AudioMixPlan,
}

/// Structured progress update for an active export task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExportProgress {
    pub frames_rendered: u64,
    pub frames_encoded: u64,
    pub total_frames: u64,
    pub last_output_pts: Option<MediaPts>,
}

/// Categorized export failure reasons surfaced as actionable UI messages (§8.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExportFailureKind {
    InsufficientDiskSpace,
    EncoderUnavailable,
    MissingAsset,
    PermissionDenied,
    IoError,
    MuxingError,
    Internal,
}

/// Lifecycle and progress events emitted by `diora-media` for an export task (§5.5, §8.2).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExportTaskEvent {
    Started {
        task_id: ExportTaskId,
        total_frames: u64,
        encoder_backend: VideoEncoderBackend,
    },
    Progress {
        task_id: ExportTaskId,
        progress: ExportProgress,
    },
    Completed {
        task_id: ExportTaskId,
        output_path: String,
        bytes_written: u64,
        total_frames: u64,
    },
    Cancelled {
        task_id: ExportTaskId,
        /// Confirms temporary output files were safely removed without mutating the project (§8.2).
        cleaned_temp_files: bool,
    },
    Failed {
        task_id: ExportTaskId,
        kind: ExportFailureKind,
        message: String,
        cleaned_temp_files: bool,
    },
}
