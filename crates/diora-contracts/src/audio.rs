use serde::{Deserialize, Serialize};

use crate::ids::{AssetId, ClipId, DocumentRevision, ProjectId, TrackId};
use crate::time::{MediaDuration, MediaPts, SampleRate};

/// Semantic role of an audio track in the independent audio mix plan (§3.4, §3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioTrackRole {
    Voiceover,
    SystemAudio,
    Microphone,
    MusicAndSfx,
}

/// A single audio clip scheduled for mixing by `diora-media` (§3.5, §6.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioClipMixItem {
    pub clip_id: ClipId,
    pub asset_id: AssetId,
    pub track_id: TrackId,
    pub role: AudioTrackRole,
    pub timeline_start_pts: MediaPts,
    pub source_start_pts: MediaPts,
    pub duration: MediaDuration,
    pub gain_db: f32,
    pub muted: bool,
    pub fade_in: Option<MediaDuration>,
    pub fade_out: Option<MediaDuration>,
}

/// Independent audio mix plan consumed by `diora-media` for CPAL playback and export muxing.
///
/// Kept strictly separate from `RenderSnapshot` per Product Plan §5.5 and §6.4:
/// the GPU renderer never receives or mixes audio samples.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioMixPlan {
    pub project_id: ProjectId,
    pub document_revision: DocumentRevision,
    pub sample_rate: SampleRate,
    pub channels: u16,
    pub master_gain_db: f32,
    pub master_muted: bool,
    pub clips: Vec<AudioClipMixItem>,
}

impl AudioMixPlan {
    /// Creates an empty stereo 48 kHz mix plan for a project revision.
    #[must_use]
    pub const fn empty(project_id: ProjectId, document_revision: DocumentRevision) -> Self {
        Self {
            project_id,
            document_revision,
            sample_rate: SampleRate::HZ_48000,
            channels: 2,
            master_gain_db: 0.0,
            master_muted: false,
            clips: Vec::new(),
        }
    }
}
