use core::cmp::Ordering;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::error::TimeError;

const NANOS_PER_SECOND: u128 = 1_000_000_000;

/// Rounding policy for integer timebase conversions when an exact tick does not align.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoundingMode {
    /// Round toward negative infinity (`floor`).
    Floor,
    /// Round to the nearest integer tick, with exact ties rounded away from zero.
    Nearest,
    /// Round toward positive infinity (`ceil`).
    Ceil,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct RawRational {
    numerator: u32,
    denominator: u32,
}

/// Strictly positive rational timebase (`numerator / denominator` seconds per tick).
///
/// Normalized to lowest terms (`gcd(numerator, denominator) == 1`) on construction
/// and deserialization. Never uses floating point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawRational")]
pub struct Timebase {
    numerator: u32,
    denominator: u32,
}

impl Timebase {
    /// `1 / 1_000_000_000` second per tick (nanoseconds).
    pub const NANOSECONDS: Self = Self {
        numerator: 1,
        denominator: 1_000_000_000,
    };

    /// `1 / 1_000_000` second per tick (microseconds).
    pub const MICROSECONDS: Self = Self {
        numerator: 1,
        denominator: 1_000_000,
    };

    /// `1 / 1_000` second per tick (milliseconds).
    pub const MILLISECONDS: Self = Self {
        numerator: 1,
        denominator: 1_000,
    };

    /// `1 / 90_000` second per tick (standard MPEG/MP4 video timescale).
    pub const MPEG_90KHZ: Self = Self {
        numerator: 1,
        denominator: 90_000,
    };

    /// `1 / 48_000` second per tick (48 kHz studio audio timescale).
    pub const AUDIO_48KHZ: Self = Self {
        numerator: 1,
        denominator: 48_000,
    };

    /// Creates a normalized positive `Timebase` (`numerator / denominator` seconds per tick).
    pub const fn new(numerator: u32, denominator: u32) -> Result<Self, TimeError> {
        if numerator == 0 {
            return Err(TimeError::ZeroNumerator);
        }
        if denominator == 0 {
            return Err(TimeError::ZeroDenominator);
        }
        let divisor = gcd_u32(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    /// Creates a `Timebase` representing `1 / timescale` seconds per tick (e.g. Core Media `CMTime`).
    pub const fn from_timescale(timescale: u32) -> Result<Self, TimeError> {
        if timescale == 0 {
            return Err(TimeError::ZeroTimescale);
        }
        Ok(Self {
            numerator: 1,
            denominator: timescale,
        })
    }

    /// Returns the normalized numerator.
    #[must_use]
    pub const fn numerator(self) -> u32 {
        self.numerator
    }

    /// Returns the normalized denominator.
    #[must_use]
    pub const fn denominator(self) -> u32 {
        self.denominator
    }
}

impl TryFrom<RawRational> for Timebase {
    type Error = TimeError;

    fn try_from(raw: RawRational) -> Result<Self, Self::Error> {
        Self::new(raw.numerator, raw.denominator)
    }
}

impl fmt::Display for Timebase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

/// Authoritative rational project/video frame rate (`numerator / denominator` frames per second).
///
/// Normalized to lowest terms on construction and deserialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawRational")]
pub struct FrameRate {
    numerator: u32,
    denominator: u32,
}

impl FrameRate {
    /// 23.976 fps (`24000 / 1001`).
    pub const FPS_23_976: Self = Self {
        numerator: 24_000,
        denominator: 1_001,
    };
    /// 24 fps (`24 / 1`).
    pub const FPS_24: Self = Self {
        numerator: 24,
        denominator: 1,
    };
    /// 25 fps (`25 / 1`).
    pub const FPS_25: Self = Self {
        numerator: 25,
        denominator: 1,
    };
    /// 29.97 fps (`30000 / 1001`).
    pub const FPS_29_97: Self = Self {
        numerator: 30_000,
        denominator: 1_001,
    };
    /// 30 fps (`30 / 1`).
    pub const FPS_30: Self = Self {
        numerator: 30,
        denominator: 1,
    };
    /// 50 fps (`50 / 1`).
    pub const FPS_50: Self = Self {
        numerator: 50,
        denominator: 1,
    };
    /// 59.94 fps (`60000 / 1001`).
    pub const FPS_59_94: Self = Self {
        numerator: 60_000,
        denominator: 1_001,
    };
    /// 60 fps (`60 / 1`).
    pub const FPS_60: Self = Self {
        numerator: 60,
        denominator: 1,
    };

    /// Creates a normalized positive `FrameRate` (`numerator / denominator` fps).
    pub const fn new(numerator: u32, denominator: u32) -> Result<Self, TimeError> {
        if numerator == 0 {
            return Err(TimeError::ZeroNumerator);
        }
        if denominator == 0 {
            return Err(TimeError::ZeroDenominator);
        }
        let divisor = gcd_u32(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    /// Creates an integer frame rate (`fps / 1`).
    pub const fn from_integer(fps: u32) -> Result<Self, TimeError> {
        Self::new(fps, 1)
    }

    /// Returns the normalized numerator.
    #[must_use]
    pub const fn numerator(self) -> u32 {
        self.numerator
    }

    /// Returns the normalized denominator.
    #[must_use]
    pub const fn denominator(self) -> u32 {
        self.denominator
    }

    /// Returns the exact per-frame duration `Timebase` (`denominator / numerator` seconds per frame).
    #[must_use]
    pub const fn frame_timebase(self) -> Timebase {
        // Because `self` is already positive and coprime, inverting preserves both invariants.
        Timebase {
            numerator: self.denominator,
            denominator: self.numerator,
        }
    }

    /// Returns `ceil(numerator / denominator)` as the nominal integer FPS for `HH:MM:SS:FF` display.
    #[must_use]
    pub const fn nominal_fps_ceil(self) -> u32 {
        let num = self.numerator as u64;
        let den = self.denominator as u64;
        let ceiled = num.div_ceil(den);
        // `num <= u32::MAX` and `den >= 1`, so `ceiled <= u32::MAX`.
        ceiled as u32
    }
}

impl TryFrom<RawRational> for FrameRate {
    type Error = TimeError;

    fn try_from(raw: RawRational) -> Result<Self, Self::Error> {
        Self::new(raw.numerator, raw.denominator)
    }
}

impl fmt::Display for FrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.denominator == 1 {
            write!(f, "{}fps", self.numerator)
        } else {
            write!(f, "{}/{}fps", self.numerator, self.denominator)
        }
    }
}

/// Zero-based non-negative frame index on a video stream or project timeline.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct FrameIndex(u64);

impl FrameIndex {
    /// Frame zero.
    pub const ZERO: Self = Self(0);

    /// Creates a `FrameIndex`.
    #[must_use]
    pub const fn new(index: u64) -> Self {
        Self(index)
    }

    /// Returns the raw integer frame index.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// Advances or rewinds the index by a signed delta, failing on underflow or overflow.
    pub const fn checked_add_signed(self, delta: i64) -> Result<Self, TimeError> {
        if delta >= 0 {
            match self.0.checked_add(delta as u64) {
                Some(v) => Ok(Self(v)),
                None => Err(TimeError::Overflow),
            }
        } else {
            let mag = delta.unsigned_abs();
            match self.0.checked_sub(mag) {
                Some(v) => Ok(Self(v)),
                None => Err(TimeError::NegativeTime),
            }
        }
    }

    /// Computes `self - other` as a signed frame offset.
    pub const fn signed_diff(self, other: Self) -> Result<i64, TimeError> {
        let diff = (self.0 as i128) - (other.0 as i128);
        if diff < i64::MIN as i128 || diff > i64::MAX as i128 {
            Err(TimeError::Overflow)
        } else {
            Ok(diff as i64)
        }
    }
}

impl fmt::Display for FrameIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "f{}", self.0)
    }
}

/// Authoritative positive audio sample rate in Hz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "u32", try_from = "u32")]
pub struct SampleRate(u32);

impl SampleRate {
    /// Fixed 48 kHz recording and mixing sample rate per Product Plan §5.4.
    pub const HZ_48000: Self = Self(48_000);

    /// Standard 44.1 kHz sample rate (for imported audio assets).
    pub const HZ_44100: Self = Self(44_100);

    /// Creates a validated non-zero `SampleRate`.
    pub const fn new(hz: u32) -> Result<Self, TimeError> {
        if hz == 0 {
            return Err(TimeError::ZeroSampleRate);
        }
        Ok(Self(hz))
    }

    /// Returns the sample rate in Hz.
    #[must_use]
    pub const fn hz(self) -> u32 {
        self.0
    }

    /// Returns the exact per-sample `Timebase` (`1 / hz` seconds per sample).
    #[must_use]
    pub const fn timebase(self) -> Timebase {
        Timebase {
            numerator: 1,
            denominator: self.0,
        }
    }
}

impl From<SampleRate> for u32 {
    fn from(value: SampleRate) -> Self {
        value.0
    }
}

impl TryFrom<u32> for SampleRate {
    type Error = TimeError;

    fn try_from(hz: u32) -> Result<Self, Self::Error> {
        Self::new(hz)
    }
}

impl fmt::Display for SampleRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}Hz", self.0)
    }
}

/// Zero-based audio sample frame index.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct SampleIndex(u64);

impl SampleIndex {
    /// Sample zero.
    pub const ZERO: Self = Self(0);

    /// Creates a `SampleIndex`.
    #[must_use]
    pub const fn new(index: u64) -> Self {
        Self(index)
    }

    /// Returns the raw sample frame count.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// Converts this sample index into an exact `MediaPts` in the sample rate's timebase.
    pub const fn to_media_pts(self, sample_rate: SampleRate) -> Result<MediaPts, TimeError> {
        if self.0 > i64::MAX as u64 {
            return Err(TimeError::Overflow);
        }
        Ok(MediaPts::new(self.0 as i64, sample_rate.timebase()))
    }
}

impl fmt::Display for SampleIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "s{}", self.0)
    }
}

/// Monotonic system clock timestamp in integer nanoseconds.
///
/// Used as the shared recording session clock base and playback anchor timestamp.
/// Wall-clock timestamps must never be placed in this type.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct MonotonicTimestampNs(u64);

impl MonotonicTimestampNs {
    /// Zero nanoseconds.
    pub const ZERO: Self = Self(0);

    /// Creates a monotonic timestamp from nanoseconds.
    #[must_use]
    pub const fn from_nanos(nanos: u64) -> Self {
        Self(nanos)
    }

    /// Returns the raw nanosecond timestamp.
    #[must_use]
    pub const fn as_nanos(self) -> u64 {
        self.0
    }

    /// Returns `self - earlier` in nanoseconds, or `None` if `self < earlier`.
    #[must_use]
    pub const fn checked_duration_since(self, earlier: Self) -> Option<u64> {
        self.0.checked_sub(earlier.0)
    }

    /// Returns `self - earlier` in nanoseconds, saturating at zero.
    #[must_use]
    pub const fn saturating_duration_since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }

    /// Adds a nanosecond delta, returning `None` on overflow.
    #[must_use]
    pub const fn checked_add_ns(self, delta_ns: u64) -> Option<Self> {
        match self.0.checked_add(delta_ns) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
}

/// Authoritative signed media presentation timestamp (`value * timebase` seconds).
///
/// Supports lossless representation of both Core Media `CMTime(value, timescale)` and
/// FFmpeg `AVRational` timestamps without intermediate floating-point conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MediaPts {
    value: i64,
    timebase: Timebase,
}

impl MediaPts {
    /// Creates a `MediaPts` from an integer tick value and timebase.
    #[must_use]
    pub const fn new(value: i64, timebase: Timebase) -> Self {
        Self { value, timebase }
    }

    /// Creates a zero `MediaPts` in the given timebase.
    #[must_use]
    pub const fn zero(timebase: Timebase) -> Self {
        Self { value: 0, timebase }
    }

    /// Losslessly converts an integer `(value, timescale)` pair (such as Core Media `CMTime`)
    /// into a `MediaPts` with timebase `1 / timescale`.
    pub const fn from_value_timescale(value: i64, timescale: u32) -> Result<Self, TimeError> {
        match Timebase::from_timescale(timescale) {
            Ok(timebase) => Ok(Self { value, timebase }),
            Err(err) => Err(err),
        }
    }

    /// Creates a `MediaPts` in nanosecond timebase.
    #[must_use]
    pub const fn from_nanoseconds(nanos: i64) -> Self {
        Self {
            value: nanos,
            timebase: Timebase::NANOSECONDS,
        }
    }

    /// Returns the signed tick value.
    #[must_use]
    pub const fn value(self) -> i64 {
        self.value
    }

    /// Returns the tick timebase.
    #[must_use]
    pub const fn timebase(self) -> Timebase {
        self.timebase
    }

    /// Compares two timestamps by exact physical instant across arbitrary timebases.
    ///
    /// Uses exact `i128` cross-multiplication:
    /// `|i64::MIN| * (u32::MAX)^2 = 2^63 * (2^32 - 1)^2 < 2^127 - 1 = i128::MAX`,
    /// so this comparison never overflows.
    #[must_use]
    pub const fn cmp_instant(self, other: Self) -> Ordering {
        let lhs = (self.value as i128)
            * (self.timebase.numerator as i128)
            * (other.timebase.denominator as i128);
        let rhs = (other.value as i128)
            * (other.timebase.numerator as i128)
            * (self.timebase.denominator as i128);
        if lhs < rhs {
            Ordering::Less
        } else if lhs > rhs {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }

    /// Returns `true` if `self` and `other` denote the exact same physical instant.
    #[must_use]
    pub const fn same_instant(self, other: Self) -> bool {
        matches!(self.cmp_instant(other), Ordering::Equal)
    }

    /// Rescales this timestamp to `target` using exact `i128` integer arithmetic.
    pub const fn rescale(
        self,
        target: Timebase,
        rounding: RoundingMode,
    ) -> Result<Self, TimeError> {
        if self.timebase.numerator == target.numerator
            && self.timebase.denominator == target.denominator
        {
            return Ok(self);
        }

        // Convert value * (src_num / src_den) / (dst_num / dst_den)
        //       = value * (src_num * dst_den) / (src_den * dst_num)
        let scale_num = (self.timebase.numerator as i128) * (target.denominator as i128);
        let scale_den = (self.timebase.denominator as i128) * (target.numerator as i128);
        let g = gcd_u128(scale_num as u128, scale_den as u128) as i128;
        let red_num = scale_num / g;
        let red_den = scale_den / g;

        let Some(numerator) = (self.value as i128).checked_mul(red_num) else {
            return Err(TimeError::Overflow);
        };
        let rescaled = div_round_i128(numerator, red_den, rounding);
        if rescaled < i64::MIN as i128 || rescaled > i64::MAX as i128 {
            return Err(TimeError::Overflow);
        }
        Ok(Self {
            value: rescaled as i64,
            timebase: target,
        })
    }

    /// Converts this timestamp into signed integer nanoseconds.
    pub const fn to_nanoseconds(self, rounding: RoundingMode) -> Result<i64, TimeError> {
        match self.rescale(Timebase::NANOSECONDS, rounding) {
            Ok(ns) => Ok(ns.value),
            Err(err) => Err(err),
        }
    }

    /// Adds a `MediaDuration` rescaled into `self.timebase`.
    pub const fn checked_add_duration(
        self,
        duration: MediaDuration,
        rounding: RoundingMode,
    ) -> Result<Self, TimeError> {
        let rescaled = match duration.rescale(self.timebase, rounding) {
            Ok(d) => d,
            Err(err) => return Err(err),
        };
        let sum = (self.value as i128) + (rescaled.ticks as i128);
        if sum < i64::MIN as i128 || sum > i64::MAX as i128 {
            return Err(TimeError::Overflow);
        }
        Ok(Self {
            value: sum as i64,
            timebase: self.timebase,
        })
    }
}

impl fmt::Display for MediaPts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}*{}", self.value, self.timebase)
    }
}

/// Non-negative exact media duration (`ticks * timebase` seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MediaDuration {
    ticks: u64,
    timebase: Timebase,
}

impl MediaDuration {
    /// Creates a `MediaDuration`.
    #[must_use]
    pub const fn new(ticks: u64, timebase: Timebase) -> Self {
        Self { ticks, timebase }
    }

    /// Creates a zero duration in the given timebase.
    #[must_use]
    pub const fn zero(timebase: Timebase) -> Self {
        Self { ticks: 0, timebase }
    }

    /// Creates a duration from `(ticks, timescale)` with timebase `1 / timescale`.
    pub const fn from_ticks_timescale(ticks: u64, timescale: u32) -> Result<Self, TimeError> {
        match Timebase::from_timescale(timescale) {
            Ok(timebase) => Ok(Self { ticks, timebase }),
            Err(err) => Err(err),
        }
    }

    /// Creates a duration from nanoseconds.
    #[must_use]
    pub const fn from_nanoseconds(nanos: u64) -> Self {
        Self {
            ticks: nanos,
            timebase: Timebase::NANOSECONDS,
        }
    }

    /// Returns the non-negative tick count.
    #[must_use]
    pub const fn ticks(self) -> u64 {
        self.ticks
    }

    /// Returns the duration timebase.
    #[must_use]
    pub const fn timebase(self) -> Timebase {
        self.timebase
    }

    /// Returns `true` if the duration is zero.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.ticks == 0
    }

    /// Compares two durations by exact physical length across arbitrary timebases.
    ///
    /// Uses exact `u128` cross-multiplication: `u64::MAX * (u32::MAX)^2 < u128::MAX`.
    #[must_use]
    pub const fn cmp_duration(self, other: Self) -> Ordering {
        let lhs = (self.ticks as u128)
            * (self.timebase.numerator as u128)
            * (other.timebase.denominator as u128);
        let rhs = (other.ticks as u128)
            * (other.timebase.numerator as u128)
            * (self.timebase.denominator as u128);
        if lhs < rhs {
            Ordering::Less
        } else if lhs > rhs {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }

    /// Rescales this duration to `target` using exact `u128` integer arithmetic.
    pub const fn rescale(
        self,
        target: Timebase,
        rounding: RoundingMode,
    ) -> Result<Self, TimeError> {
        if self.timebase.numerator == target.numerator
            && self.timebase.denominator == target.denominator
        {
            return Ok(self);
        }

        let scale_num = (self.timebase.numerator as u128) * (target.denominator as u128);
        let scale_den = (self.timebase.denominator as u128) * (target.numerator as u128);
        let g = gcd_u128(scale_num, scale_den);
        let red_num = scale_num / g;
        let red_den = scale_den / g;

        let Some(numerator) = (self.ticks as u128).checked_mul(red_num) else {
            return Err(TimeError::Overflow);
        };
        let Some(rescaled) = div_round_u128(numerator, red_den, rounding) else {
            return Err(TimeError::Overflow);
        };
        if rescaled > u64::MAX as u128 {
            return Err(TimeError::Overflow);
        }
        Ok(Self {
            ticks: rescaled as u64,
            timebase: target,
        })
    }

    /// Converts this duration into integer nanoseconds.
    pub const fn to_nanoseconds(self, rounding: RoundingMode) -> Result<u64, TimeError> {
        match self.rescale(Timebase::NANOSECONDS, rounding) {
            Ok(ns) => Ok(ns.ticks),
            Err(err) => Err(err),
        }
    }
}

/// Half-open `[start, start + duration)` media time span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MediaTimeRange {
    pub start: MediaPts,
    pub duration: MediaDuration,
}

impl MediaTimeRange {
    /// Creates a new media time range.
    #[must_use]
    pub const fn new(start: MediaPts, duration: MediaDuration) -> Self {
        Self { start, duration }
    }

    /// Computes the exclusive end PTS in `start.timebase()`.
    pub const fn end_pts(self, rounding: RoundingMode) -> Result<MediaPts, TimeError> {
        self.start.checked_add_duration(self.duration, rounding)
    }
}

/// Non-drop-frame `HH:MM:SS:FF` UI timecode representation derived from `ProjectTime`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Timecode {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u32,
}

impl fmt::Display for Timecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02}:{:02}:{:02}:{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }
}

/// Authoritative project timeline position expressed as an integer `FrameIndex`
/// paired with a rational `FrameRate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectTime {
    pub frame_index: FrameIndex,
    pub frame_rate: FrameRate,
}

impl ProjectTime {
    /// Creates a `ProjectTime`.
    #[must_use]
    pub const fn new(frame_index: FrameIndex, frame_rate: FrameRate) -> Self {
        Self {
            frame_index,
            frame_rate,
        }
    }

    /// Creates frame 0 at the given rational frame rate.
    #[must_use]
    pub const fn zero(frame_rate: FrameRate) -> Self {
        Self {
            frame_index: FrameIndex::ZERO,
            frame_rate,
        }
    }

    /// Converts this `ProjectTime` losslessly into a `MediaPts` in `frame_rate.frame_timebase()`.
    pub const fn to_media_pts(self) -> Result<MediaPts, TimeError> {
        if self.frame_index.value() > i64::MAX as u64 {
            return Err(TimeError::Overflow);
        }
        Ok(MediaPts::new(
            self.frame_index.value() as i64,
            self.frame_rate.frame_timebase(),
        ))
    }

    /// Maps a non-negative `MediaPts` onto a `ProjectTime` at `frame_rate`.
    pub const fn from_media_pts(
        pts: MediaPts,
        frame_rate: FrameRate,
        rounding: RoundingMode,
    ) -> Result<Self, TimeError> {
        if pts.value() < 0 {
            return Err(TimeError::NegativeTime);
        }
        let rescaled = match pts.rescale(frame_rate.frame_timebase(), rounding) {
            Ok(v) => v,
            Err(err) => return Err(err),
        };
        if rescaled.value() < 0 {
            return Err(TimeError::NegativeTime);
        }
        Ok(Self {
            frame_index: FrameIndex::new(rescaled.value() as u64),
            frame_rate,
        })
    }

    /// Converts this `ProjectTime` into integer nanoseconds.
    pub const fn to_nanoseconds(self, rounding: RoundingMode) -> Result<u64, TimeError> {
        let duration =
            MediaDuration::new(self.frame_index.value(), self.frame_rate.frame_timebase());
        duration.to_nanoseconds(rounding)
    }

    /// Converts this `ProjectTime` into an audio `SampleIndex` at `sample_rate`.
    pub const fn to_sample_index(
        self,
        sample_rate: SampleRate,
        rounding: RoundingMode,
    ) -> Result<SampleIndex, TimeError> {
        let duration =
            MediaDuration::new(self.frame_index.value(), self.frame_rate.frame_timebase());
        match duration.rescale(sample_rate.timebase(), rounding) {
            Ok(samples) => Ok(SampleIndex::new(samples.ticks())),
            Err(err) => Err(err),
        }
    }

    /// Formats this `ProjectTime` as `HH:MM:SS:FF` UI timecode using nominal integer FPS.
    #[must_use]
    pub const fn to_timecode(self) -> Timecode {
        let fps = self.frame_rate.nominal_fps_ceil() as u64;
        let total_frames = self.frame_index.value();
        let frames = (total_frames % fps) as u32;
        let total_seconds = total_frames / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) as u32;
        Timecode {
            hours,
            minutes,
            seconds,
            frames,
        }
    }

    /// Advances or rewinds by a signed frame delta, keeping the same `FrameRate`.
    pub const fn checked_add_frames(self, delta: i64) -> Result<Self, TimeError> {
        match self.frame_index.checked_add_signed(delta) {
            Ok(frame_index) => Ok(Self {
                frame_index,
                frame_rate: self.frame_rate,
            }),
            Err(err) => Err(err),
        }
    }

    /// Returns `self.frame_index - other.frame_index`, failing if frame rates differ.
    pub const fn frame_diff(self, other: Self) -> Result<i64, TimeError> {
        if self.frame_rate.numerator() != other.frame_rate.numerator()
            || self.frame_rate.denominator() != other.frame_rate.denominator()
        {
            return Err(TimeError::FrameRateMismatch {
                left: self.frame_rate,
                right: other.frame_rate,
            });
        }
        self.frame_index.signed_diff(other.frame_index)
    }
}

/// Transport clock policy for playback, mute preview, pause, frame stepping, and scrubbing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransportClockPolicy {
    /// Normal playback driven by the CPAL `AudioPlaybackClock`.
    AudioMaster,
    /// Playback without active audio output (muted or no audio stream), driven by monotonic clock.
    MonotonicFreeRun,
    /// Timeline playback is paused at a fixed frame.
    Paused,
    /// User is stepping frame-by-frame.
    FrameStep,
    /// User is actively scrubbing the playhead.
    Scrubbing,
}

/// Source of output buffer latency used by `AudioPlaybackClock` (Product Plan §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioLatencySource {
    /// Stream latency reported directly by the audio backend (preferred).
    BackendReported { latency_ns: u64 },
    /// Calibrated output buffer frame count fallback when backend latency is unavailable.
    CalibratedBufferFrames { buffer_frames: u64 },
}

/// Operational state of the audio playback master clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioClockState {
    /// Audio stream is healthy and advancing playback time.
    Running,
    /// Video clock advancement is held while recovering from an audio underrun.
    HeldForUnderrun,
    /// Video clock advancement is held while switching audio output devices.
    HeldForDeviceSwitch,
    /// Video clock advancement is held while rebuilding the CPAL output stream.
    HeldForStreamRebuild,
    /// Playback clock is stopped.
    Stopped,
}

/// Master playback clock derived from CPAL submitted sample cursor, monotonic anchor,
/// and output latency (Product Plan §5.5, §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AudioPlaybackClock {
    /// Output stream sample rate.
    pub sample_rate: SampleRate,
    /// Cumulative audio sample frames submitted to the output callback since `anchor_project_pts`.
    pub submitted_sample_cursor: SampleIndex,
    /// Monotonic system timestamp captured when `submitted_sample_cursor` was observed.
    pub anchor_monotonic_ns: MonotonicTimestampNs,
    /// Project media PTS corresponding to sample 0 of the current playback anchor.
    pub anchor_project_pts: MediaPts,
    /// Output pipeline latency subtracted from the submitted cursor to obtain audible time.
    pub output_latency: AudioLatencySource,
    /// Current clock health/hold state.
    pub state: AudioClockState,
}

impl AudioPlaybackClock {
    /// Computes the effective output latency in nanoseconds using exact integer arithmetic.
    pub const fn effective_latency_ns(&self) -> Result<u64, TimeError> {
        match self.output_latency {
            AudioLatencySource::BackendReported { latency_ns } => Ok(latency_ns),
            AudioLatencySource::CalibratedBufferFrames { buffer_frames } => {
                let dur = MediaDuration::new(buffer_frames, self.sample_rate.timebase());
                dur.to_nanoseconds(RoundingMode::Nearest)
            }
        }
    }

    /// Evaluates the audible playback `MediaPts` (in `Timebase::NANOSECONDS`) at `now_monotonic_ns`.
    ///
    /// When `state` is not `AudioClockState::Running` (e.g. underrun, device switch, or stream
    /// rebuild), video clock advancement pauses at the last audible anchor instead of extrapolating
    /// forward with monotonic time.
    pub const fn evaluate_pts_at(
        &self,
        now_monotonic_ns: MonotonicTimestampNs,
    ) -> Result<MediaPts, TimeError> {
        let submitted_dur = MediaDuration::new(
            self.submitted_sample_cursor.value(),
            self.sample_rate.timebase(),
        );
        let submitted_ns = match submitted_dur.to_nanoseconds(RoundingMode::Floor) {
            Ok(ns) => ns,
            Err(err) => return Err(err),
        };
        let latency_ns = match self.effective_latency_ns() {
            Ok(ns) => ns,
            Err(err) => return Err(err),
        };
        let audible_at_anchor_ns = submitted_ns.saturating_sub(latency_ns);
        let elapsed_ns = match self.state {
            AudioClockState::Running => {
                now_monotonic_ns.saturating_duration_since(self.anchor_monotonic_ns)
            }
            AudioClockState::HeldForUnderrun
            | AudioClockState::HeldForDeviceSwitch
            | AudioClockState::HeldForStreamRebuild
            | AudioClockState::Stopped => 0,
        };
        let Some(offset_ns) = audible_at_anchor_ns.checked_add(elapsed_ns) else {
            return Err(TimeError::Overflow);
        };
        let anchor_ns = match self.anchor_project_pts.to_nanoseconds(RoundingMode::Floor) {
            Ok(ns) => ns,
            Err(err) => return Err(err),
        };
        let total_ns = (anchor_ns as i128) + (offset_ns as i128);
        if total_ns < i64::MIN as i128 || total_ns > i64::MAX as i128 {
            return Err(TimeError::Overflow);
        }
        Ok(MediaPts::from_nanoseconds(total_ns as i64))
    }

    /// Evaluates the audible `ProjectTime` at `now_monotonic_ns` for `target_frame_rate`.
    pub const fn evaluate_project_time_at(
        &self,
        now_monotonic_ns: MonotonicTimestampNs,
        target_frame_rate: FrameRate,
        rounding: RoundingMode,
    ) -> Result<ProjectTime, TimeError> {
        let pts = match self.evaluate_pts_at(now_monotonic_ns) {
            Ok(v) => v,
            Err(err) => return Err(err),
        };
        ProjectTime::from_media_pts(pts, target_frame_rate, rounding)
    }
}

const fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

const fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Divides `numerator` by positive `denominator` with exact signed rounding.
const fn div_round_i128(numerator: i128, denominator: i128, rounding: RoundingMode) -> i128 {
    let q = numerator / denominator;
    let r = numerator % denominator;
    if r == 0 {
        return q;
    }
    match rounding {
        RoundingMode::Floor => {
            if r < 0 {
                q - 1
            } else {
                q
            }
        }
        RoundingMode::Ceil => {
            if r > 0 {
                q + 1
            } else {
                q
            }
        }
        RoundingMode::Nearest => {
            let abs_r = r.unsigned_abs();
            let den = denominator as u128;
            // Round half away from zero: 2 * |r| >= den, computed without overflow via `abs_r >= den - abs_r`.
            if abs_r >= den - abs_r {
                if r > 0 { q + 1 } else { q - 1 }
            } else {
                q
            }
        }
    }
}

/// Divides `numerator` by positive `denominator` with exact unsigned rounding.
const fn div_round_u128(
    numerator: u128,
    denominator: u128,
    rounding: RoundingMode,
) -> Option<u128> {
    let q = numerator / denominator;
    let r = numerator % denominator;
    if r == 0 {
        return Some(q);
    }
    match rounding {
        RoundingMode::Floor => Some(q),
        RoundingMode::Ceil => q.checked_add(1),
        RoundingMode::Nearest => {
            if r >= denominator - r {
                q.checked_add(1)
            } else {
                Some(q)
            }
        }
    }
}

// Compile-time check that NANOS_PER_SECOND matches Timebase::NANOSECONDS.
const _: () = {
    assert!(Timebase::NANOSECONDS.denominator() as u128 == NANOS_PER_SECOND);
};
