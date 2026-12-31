use core::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::ContractValidationError;
use crate::ids::{
    CaptureSourceId, ContentHash, FormatVersion, ProjectId, ProjectRelativePath, RecordingSessionId,
};
use crate::media::Dimensions2D;
use crate::time::{
    FrameRate, MediaDuration, MediaPts, MonotonicTimestampNs, SampleIndex, SampleRate,
};

/// Fixed WAV PCM recording output sample rate mandated by Product Plan §5.4 (48 kHz).
pub const RECORDING_AUDIO_SAMPLE_RATE: SampleRate = SampleRate::HZ_48000;

/// Fixed WAV PCM recording output bit depth mandated by Product Plan §5.4 (24-bit).
pub const RECORDING_AUDIO_BIT_DEPTH: u16 = 24;

/// Operating-system capture source category selected explicitly by the user (§3.1, §10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CaptureSourceKind {
    Display,
    Window,
    ScreenRegion,
    Camera,
    SystemAudio,
    Microphone,
}

/// Independent recording track role kept separate during capture (§3.1, §5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RecordingTrackKind {
    ScreenVideo,
    CameraVideo,
    SystemAudio,
    MicrophoneAudio,
}

impl RecordingTrackKind {
    /// Returns `true` if this track produces video segments.
    #[must_use]
    pub const fn is_video(self) -> bool {
        matches!(self, Self::ScreenVideo | Self::CameraVideo)
    }

    /// Returns `true` if this track produces WAV PCM audio.
    #[must_use]
    pub const fn is_audio(self) -> bool {
        matches!(self, Self::SystemAudio | Self::MicrophoneAudio)
    }

    /// Returns `true` if `source_kind` is a valid capture source for this recording track role.
    #[must_use]
    pub const fn accepts_source_kind(self, source_kind: CaptureSourceKind) -> bool {
        matches!(
            (self, source_kind),
            (
                Self::ScreenVideo,
                CaptureSourceKind::Display
                    | CaptureSourceKind::Window
                    | CaptureSourceKind::ScreenRegion
            ) | (Self::CameraVideo, CaptureSourceKind::Camera)
                | (Self::SystemAudio, CaptureSourceKind::SystemAudio)
                | (Self::MicrophoneAudio, CaptureSourceKind::Microphone)
        )
    }
}

/// Lifecycle state of a recording session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RecordingState {
    Idle,
    Starting,
    Recording,
    Paused,
    Stopping,
    Completed,
    Failed,
    Recovered,
}

/// Descriptor for one independent input source enrolled in a recording session (§3.1, §5.3, §5.4).
///
/// Audio fields here preserve the input capture device's reported format; the normalized WAV PCM
/// track written to disk is recorded separately in [`RecordingAudioTrackRecord`] at 48 kHz / 24-bit.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RecordingSourceDescriptor {
    pub source_id: CaptureSourceId,
    pub track_kind: RecordingTrackKind,
    pub source_kind: CaptureSourceKind,
    /// Human-readable source label shown in UI; never populated with sensitive window contents.
    pub display_label: String,
    pub target_frame_rate: Option<FrameRate>,
    pub dimensions: Option<Dimensions2D>,
    pub sample_rate: Option<SampleRate>,
    pub channels: Option<u16>,
    pub bit_depth: Option<u16>,
    pub codec_name: String,
}

/// Records a pause/resume sync-segment transition so pause duration is excluded from media time (§5.3).
///
/// Segment `0` is always the initial active segment starting at `session_start_monotonic_ns`.
/// Each entry in [`RecordingSessionManifest::sync_segments`] corresponds to a subsequent
/// contiguous index (`1, 2, ...`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SyncSegmentBoundary {
    pub sync_segment_index: u32,
    pub paused_at_monotonic_ns: MonotonicTimestampNs,
    pub resumed_at_monotonic_ns: Option<MonotonicTimestampNs>,
    /// Session media PTS at the pause/resume cut point.
    pub session_media_pts: MediaPts,
}

/// Per-source mapping from native source PTS to the shared recording session monotonic clock (§5.3, §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClockMappingRecord {
    pub source_id: CaptureSourceId,
    pub sync_segment_index: u32,
    pub session_monotonic_ns: MonotonicTimestampNs,
    pub source_pts: MediaPts,
    pub session_pts: MediaPts,
    /// Measured clock drift in integer nanoseconds relative to the session monotonic clock.
    pub measured_drift_ns: i64,
}

/// Recovery log entry appended after a ~1s IDR-aligned H.264 MP4 segment is flushed and
/// atomically renamed from `.part` to `.mp4` (§3.1, §5.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RecordingSegmentRecord {
    pub source_id: CaptureSourceId,
    pub segment_index: u64,
    pub sync_segment_index: u32,
    pub session_start_pts: MediaPts,
    pub duration: MediaDuration,
    pub content_hash: ContentHash,
    pub relative_path: ProjectRelativePath,
    pub starts_with_idr: bool,
}

/// Normalized independent WAV PCM recording track written to disk (fixed 48 kHz, 24-bit per §5.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RecordingAudioTrackRecord {
    pub source_id: CaptureSourceId,
    pub relative_path: ProjectRelativePath,
    pub sample_rate: SampleRate,
    pub channels: u16,
    pub bit_depth: u16,
    pub session_start_pts: MediaPts,
    pub committed_samples: SampleIndex,
    pub content_hash: Option<ContentHash>,
}

/// Per-video-source frame reception and drop telemetry (§3.1, §5.4, §8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VideoDropStats {
    pub source_id: CaptureSourceId,
    pub frames_received: u64,
    pub frames_written: u64,
    pub frames_dropped: u64,
    pub max_frame_interval_ns: u64,
}

/// Durable recording session manifest persisted before capture starts and updated via
/// atomic segment recovery entries (§3.1, §5.4, §5.5).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RecordingSessionManifest {
    pub schema_version: FormatVersion,
    pub session_id: RecordingSessionId,
    pub project_id: ProjectId,
    /// Wall-clock RFC 3339 string for file metadata and diagnostics ONLY (never used for frame timing).
    pub created_wall_clock_rfc3339: String,
    pub session_start_monotonic_ns: MonotonicTimestampNs,
    pub state: RecordingState,
    pub sources: Vec<RecordingSourceDescriptor>,
    pub sync_segments: Vec<SyncSegmentBoundary>,
    pub clock_mappings: Vec<ClockMappingRecord>,
    pub video_segments: Vec<RecordingSegmentRecord>,
    pub audio_tracks: Vec<RecordingAudioTrackRecord>,
    pub video_stats: Vec<VideoDropStats>,
    /// Incomplete `.part` files quarantined during crash recovery (§5.4, §8.3).
    pub quarantined_part_files: Vec<ProjectRelativePath>,
}

impl RecordingSessionManifest {
    /// Validates cross-record consistency, source/track compatibility, sync-segment integrity,
    /// project-relative path safety, and Product Plan §5.4 recording format invariants.
    pub fn validate(&self) -> Result<(), ContractValidationError> {
        let mut source_kinds: HashMap<CaptureSourceId, RecordingTrackKind> =
            HashMap::with_capacity(self.sources.len());

        for source in &self.sources {
            if source_kinds
                .insert(source.source_id, source.track_kind)
                .is_some()
            {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!("duplicate capture source id {}", source.source_id),
                });
            }
            if !source.track_kind.accepts_source_kind(source.source_kind) {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "source {} has incompatible track_kind {:?} and source_kind {:?}",
                        source.source_id, source.track_kind, source.source_kind
                    ),
                });
            }
            if source.codec_name.trim().is_empty() {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!("source {} has empty codec_name", source.source_id),
                });
            }
            if source.track_kind.is_video()
                && (source.target_frame_rate.is_none() || source.dimensions.is_none())
            {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "video source {} must specify target_frame_rate and dimensions",
                        source.source_id
                    ),
                });
            }
            if source.track_kind.is_audio() {
                let channels = source.channels.unwrap_or(0);
                let bit_depth = source.bit_depth.unwrap_or(0);
                if source.sample_rate.is_none() || channels == 0 || bit_depth == 0 {
                    return Err(ContractValidationError::InvalidRecordingManifest {
                        reason: format!(
                            "audio source {} must specify sample_rate, channels > 0, and bit_depth > 0",
                            source.source_id
                        ),
                    });
                }
            }
        }

        // Segment 0 is the implicit initial recording segment starting at session_start_monotonic_ns.
        let mut active_sync_segments: HashSet<u32> =
            HashSet::with_capacity(self.sync_segments.len() + 1);
        active_sync_segments.insert(0);

        let mut min_next_pause_ns = self.session_start_monotonic_ns;
        let mut prev_boundary_pts: Option<MediaPts> = None;
        let mut saw_unresumed_pause = false;

        for (offset, boundary) in self.sync_segments.iter().enumerate() {
            let expected_index = u32::try_from(offset + 1).map_err(|_| {
                ContractValidationError::InvalidRecordingManifest {
                    reason: String::from("sync_segments length overflowed u32"),
                }
            })?;
            if boundary.sync_segment_index != expected_index {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "sync_segments[{offset}] expected sync_segment_index {expected_index}, got {}",
                        boundary.sync_segment_index
                    ),
                });
            }
            if saw_unresumed_pause {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "sync segment {} follows an unresumed pause boundary",
                        boundary.sync_segment_index
                    ),
                });
            }
            if boundary.paused_at_monotonic_ns < min_next_pause_ns {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "sync segment {} paused_at_monotonic_ns ({}) precedes previous anchor ({})",
                        boundary.sync_segment_index,
                        boundary.paused_at_monotonic_ns.as_nanos(),
                        min_next_pause_ns.as_nanos()
                    ),
                });
            }
            if let Some(prev_pts) = prev_boundary_pts
                && boundary.session_media_pts.cmp_instant(prev_pts) == Ordering::Less
            {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "sync segment {} session_media_pts moves backward relative to previous boundary",
                        boundary.sync_segment_index
                    ),
                });
            }
            prev_boundary_pts = Some(boundary.session_media_pts);

            if let Some(resumed_ns) = boundary.resumed_at_monotonic_ns {
                if resumed_ns < boundary.paused_at_monotonic_ns {
                    return Err(ContractValidationError::InvalidRecordingManifest {
                        reason: format!(
                            "sync segment {} resumed_at_monotonic_ns ({}) precedes paused_at_monotonic_ns ({})",
                            boundary.sync_segment_index,
                            resumed_ns.as_nanos(),
                            boundary.paused_at_monotonic_ns.as_nanos()
                        ),
                    });
                }
                min_next_pause_ns = resumed_ns;
                active_sync_segments.insert(boundary.sync_segment_index);
            } else {
                saw_unresumed_pause = true;
            }
        }

        for mapping in &self.clock_mappings {
            if !source_kinds.contains_key(&mapping.source_id) {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "clock mapping references unknown source {}",
                        mapping.source_id
                    ),
                });
            }
            if !active_sync_segments.contains(&mapping.sync_segment_index) {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "clock mapping for source {} references unknown or unresumed sync_segment_index {}",
                        mapping.source_id, mapping.sync_segment_index
                    ),
                });
            }
        }

        for segment in &self.video_segments {
            let Some(kind) = source_kinds.get(&segment.source_id) else {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "video segment {} references unknown source {}",
                        segment.segment_index, segment.source_id
                    ),
                });
            };
            if !kind.is_video() {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "video segment {} references non-video source {}",
                        segment.segment_index, segment.source_id
                    ),
                });
            }
            if !active_sync_segments.contains(&segment.sync_segment_index) {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "video segment {} references unknown or unresumed sync_segment_index {}",
                        segment.segment_index, segment.sync_segment_index
                    ),
                });
            }
            if !segment.starts_with_idr {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "video segment {} must start with an IDR keyframe",
                        segment.segment_index
                    ),
                });
            }
            if segment.duration.is_zero() {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "video segment {} must have non-zero duration",
                        segment.segment_index
                    ),
                });
            }
            if segment.relative_path.ends_with(".part") {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "committed video segment {} must not reference temporary .part path {:?}",
                        segment.segment_index,
                        segment.relative_path.as_str()
                    ),
                });
            }
        }

        for track in &self.audio_tracks {
            let Some(kind) = source_kinds.get(&track.source_id) else {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!("audio track references unknown source {}", track.source_id),
                });
            };
            if !kind.is_audio() {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "audio track references non-audio source {}",
                        track.source_id
                    ),
                });
            }
            if track.sample_rate != RECORDING_AUDIO_SAMPLE_RATE {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "audio track for source {} must be recorded at {}, got {}",
                        track.source_id, RECORDING_AUDIO_SAMPLE_RATE, track.sample_rate
                    ),
                });
            }
            if track.bit_depth != RECORDING_AUDIO_BIT_DEPTH {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "audio track for source {} must be {}-bit PCM WAV, got {}-bit",
                        track.source_id, RECORDING_AUDIO_BIT_DEPTH, track.bit_depth
                    ),
                });
            }
            if track.channels == 0 {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "audio track for source {} must have channels > 0",
                        track.source_id
                    ),
                });
            }
            if track.relative_path.ends_with(".part") {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "audio track for source {} must not reference temporary .part path {:?}",
                        track.source_id,
                        track.relative_path.as_str()
                    ),
                });
            }
        }

        for stats in &self.video_stats {
            let Some(kind) = source_kinds.get(&stats.source_id) else {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!("video stats reference unknown source {}", stats.source_id),
                });
            };
            if !kind.is_video() {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!("video stats reference non-video source {}", stats.source_id),
                });
            }
            if stats.frames_written > stats.frames_received {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "video stats for source {} have frames_written ({}) > frames_received ({})",
                        stats.source_id, stats.frames_written, stats.frames_received
                    ),
                });
            }
        }

        for quarantined in &self.quarantined_part_files {
            if !quarantined.ends_with(".part") {
                return Err(ContractValidationError::InvalidRecordingManifest {
                    reason: format!(
                        "quarantined_part_files entry {:?} must end with .part",
                        quarantined.as_str()
                    ),
                });
            }
        }

        Ok(())
    }
}
