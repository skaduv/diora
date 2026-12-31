use thiserror::Error;

use crate::time::FrameRate;

/// Errors arising from authoritative integer/rational time and clock calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TimeError {
    /// A strictly positive rational numerator was zero.
    #[error("rational numerator must be greater than zero")]
    ZeroNumerator,

    /// A rational denominator was zero.
    #[error("rational denominator must be greater than zero")]
    ZeroDenominator,

    /// A media timescale was zero.
    #[error("media timescale must be greater than zero")]
    ZeroTimescale,

    /// An audio sample rate was zero.
    #[error("audio sample rate must be greater than zero")]
    ZeroSampleRate,

    /// Integer arithmetic overflowed the target representation.
    #[error("time arithmetic overflowed target bounds")]
    Overflow,

    /// Two project times used different frame rates for a frame-indexed operation.
    #[error("project frame rates do not match: left {left}, right {right}")]
    FrameRateMismatch { left: FrameRate, right: FrameRate },

    /// A non-negative time domain received a negative media timestamp or index.
    #[error("time value must be non-negative")]
    NegativeTime,
}

/// Errors arising from validating cross-engine contract invariants.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ContractValidationError {
    /// Time or clock invariant failure.
    #[error(transparent)]
    Time(#[from] TimeError),

    /// Width or height was zero or otherwise invalid.
    #[error("dimensions must be non-zero, got {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },

    /// Project-relative path failed lexical containment validation.
    #[error("invalid project-relative path: {reason}")]
    InvalidRelativePath { reason: String },

    /// Content hash hex string failed length or character validation.
    #[error("invalid BLAKE3 hex digest: {reason}")]
    InvalidContentHash { reason: String },

    /// Video frame plane layout failed format or stride checks.
    #[error("invalid media frame plane layout: {reason}")]
    InvalidPlaneLayout { reason: String },

    /// Recording session manifest failed consistency checks.
    #[error("invalid recording session manifest: {reason}")]
    InvalidRecordingManifest { reason: String },

    /// Export profile failed container/codec/alpha or audio constraints.
    #[error("invalid export profile: {reason}")]
    InvalidExportProfile { reason: String },
}
