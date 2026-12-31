use core::cmp::Ordering;

use diora_contracts::{
    ActorId, ActorRenderItem, ActorRenderPayload, AspectPreset, AssetId, AssetKind,
    AssetPathStatus, AssetStorageMode, AudioClipMixItem, AudioClockState, AudioLatencySource,
    AudioMixPlan, AudioPlaybackClock, AudioStreamInfo, AudioTrackRole, CONTRACT_SCHEMA_VERSION,
    CacheFingerprintInput, CameraActorSnapshot, CameraOpticsSnapshot, CameraSnapshot,
    CaptureSourceId, CaptureSourceKind, ClipId, ClockMappingRecord, ColorDescription, ColorRgba,
    ContentHash, ContractValidationError, DeviceActorSnapshot, DeviceCategory, Dimensions2D,
    DocumentRevision, EncoderAvailability, ExportAudioConfig, ExportContainer, ExportFailureKind,
    ExportProfile, ExportProgress, ExportTaskEvent, ExportTaskId, ExportTaskRequest,
    FlowActorSnapshot, FocusCueKind, FocusCueSnapshot, FormatVersion, FrameIndex, FrameOwnership,
    FramePlaneLayout, FrameRate, FrameRequestPurpose, MaterialSnapshot, MediaAssetDescriptor,
    MediaDuration, MediaFrameDescriptor, MediaPts, MediaTimeRange, MonotonicTimestampNs,
    NormalizedRect, PickResult, PixelFormat, ProjectId, ProjectRelativePath, ProjectTime,
    QualityTier, RECORDING_AUDIO_BIT_DEPTH, RECORDING_AUDIO_SAMPLE_RATE, RecordingAudioTrackRecord,
    RecordingSegmentRecord, RecordingSessionId, RecordingSessionManifest,
    RecordingSourceDescriptor, RecordingState, RecordingTrackKind, RenderDiagnostics,
    RenderSnapshot, RoundingMode, SampleIndex, SampleRate, ScreenActorSnapshot, ScreenFitMode,
    SpatialCardSnapshot, SpatialEffectsSnapshot, SubtitleRenderItem, SubtitleTrackSlot,
    SyncSegmentBoundary, TextStyleSnapshot, TimeError, Timebase, Timecode, TrackId, Transform3D,
    TransportClockPolicy, VideoCodec, VideoDropStats, VideoEncoderBackend, VideoStreamInfo,
};
use glam::{Quat, Vec2, Vec3};

fn roundtrip_ron<T>(value: &T) -> T
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + core::fmt::Debug,
{
    let encoded = ron::to_string(value).expect("serialize to RON");
    let decoded: T = ron::from_str(&encoded).expect("deserialize from RON");
    assert_eq!(&decoded, value);
    decoded
}

#[test]
fn ids_revisions_and_content_hash_roundtrip() {
    let project_id = ProjectId::new_v4();
    let parsed: ProjectId = project_id.to_string().parse().expect("parse UUID");
    assert_eq!(parsed, project_id);
    assert_eq!(parsed.as_uuid(), project_id.as_uuid());
    roundtrip_ron(&project_id);

    assert_eq!(DocumentRevision::INITIAL.value(), 0);
    assert_eq!(
        DocumentRevision::INITIAL.next(),
        Some(DocumentRevision::new(1))
    );
    assert_eq!(DocumentRevision::new(u64::MAX).next(), None);

    assert!(FormatVersion::new(1, 0) < FormatVersion::new(1, 1));
    assert!(FormatVersion::new(1, 9) < FormatVersion::new(2, 0));
    assert_eq!(CONTRACT_SCHEMA_VERSION.to_string(), "1.0");

    let digest = ContentHash::from_bytes([0xAB; 32]);
    let upper_hex = digest.to_hex().to_uppercase();
    assert_eq!(upper_hex.len(), ContentHash::HEX_LEN);
    let parsed_hash = ContentHash::from_hex(&upper_hex).expect("parse uppercase hex");
    assert_eq!(parsed_hash, digest);
    roundtrip_ron(&digest);

    assert!(matches!(
        ContentHash::from_hex("abcd"),
        Err(ContractValidationError::InvalidContentHash { .. })
    ));
    let invalid_char_hex = format!("{}zz", "00".repeat(31));
    assert!(matches!(
        ContentHash::from_hex(&invalid_char_hex),
        Err(ContractValidationError::InvalidContentHash { .. })
    ));
    assert!(ron::from_str::<ContentHash>("\"not-a-hash\"").is_err());
}

#[test]
fn rational_timebase_frame_rate_and_sample_rate_invariants() {
    let tb = Timebase::new(2, 60).expect("valid timebase");
    assert_eq!(tb.numerator(), 1);
    assert_eq!(tb.denominator(), 30);
    roundtrip_ron(&tb);

    let fr = FrameRate::new(60, 2).expect("valid frame rate");
    assert_eq!(fr, FrameRate::FPS_30);
    assert_eq!(fr.frame_timebase(), Timebase::new(1, 30).unwrap());
    assert_eq!(FrameRate::FPS_29_97.nominal_fps_ceil(), 30);
    assert_eq!(FrameRate::FPS_59_94.nominal_fps_ceil(), 60);
    assert_eq!(FrameRate::FPS_23_976.nominal_fps_ceil(), 24);
    roundtrip_ron(&fr);

    assert_eq!(Timebase::new(0, 30), Err(TimeError::ZeroNumerator));
    assert_eq!(Timebase::new(1, 0), Err(TimeError::ZeroDenominator));
    assert_eq!(Timebase::from_timescale(0), Err(TimeError::ZeroTimescale));
    assert_eq!(FrameRate::new(0, 1), Err(TimeError::ZeroNumerator));
    assert_eq!(FrameRate::new(30, 0), Err(TimeError::ZeroDenominator));
    assert_eq!(SampleRate::new(0), Err(TimeError::ZeroSampleRate));

    // Corrupted RON files must fail deserialization rather than constructing invalid rationals.
    assert!(ron::from_str::<Timebase>("(numerator: 1, denominator: 0)").is_err());
    assert!(ron::from_str::<Timebase>("(numerator: 0, denominator: 90000)").is_err());
    assert!(ron::from_str::<FrameRate>("(numerator: 30, denominator: 0)").is_err());
    assert!(ron::from_str::<SampleRate>("0").is_err());
}

#[test]
fn media_pts_exact_cmtime_comparison_and_rounding() {
    // Lossless Core Media CMTime(value, timescale) conversion without floats.
    let cm_pts = MediaPts::from_value_timescale(3_000, 90_000).expect("valid CMTime");
    let frame_pts = MediaPts::new(1, FrameRate::FPS_30.frame_timebase());
    assert!(cm_pts.same_instant(frame_pts));
    assert_eq!(cm_pts.cmp_instant(frame_pts), Ordering::Equal);

    let earlier = MediaPts::from_value_timescale(1, 60).unwrap();
    assert_eq!(earlier.cmp_instant(frame_pts), Ordering::Less);

    // Extreme bounds must never overflow i128 cross-multiplication.
    let min_pts = MediaPts::new(i64::MIN, Timebase::new(u32::MAX, u32::MAX - 1).unwrap());
    let max_pts = MediaPts::new(i64::MAX, Timebase::new(u32::MAX, u32::MAX - 1).unwrap());
    assert_eq!(min_pts.cmp_instant(max_pts), Ordering::Less);

    // Exact rescaling with positive and negative values across all rounding modes.
    let half_tb = Timebase::new(1, 2).unwrap();
    let unit_tb = Timebase::new(1, 1).unwrap();

    // +3/2 = +1.5
    let pos_half = MediaPts::new(3, half_tb);
    assert_eq!(
        pos_half
            .rescale(unit_tb, RoundingMode::Floor)
            .unwrap()
            .value(),
        1
    );
    assert_eq!(
        pos_half
            .rescale(unit_tb, RoundingMode::Nearest)
            .unwrap()
            .value(),
        2
    );
    assert_eq!(
        pos_half
            .rescale(unit_tb, RoundingMode::Ceil)
            .unwrap()
            .value(),
        2
    );

    // -3/2 = -1.5
    let neg_half = MediaPts::new(-3, half_tb);
    assert_eq!(
        neg_half
            .rescale(unit_tb, RoundingMode::Floor)
            .unwrap()
            .value(),
        -2
    );
    assert_eq!(
        neg_half
            .rescale(unit_tb, RoundingMode::Nearest)
            .unwrap()
            .value(),
        -2
    );
    assert_eq!(
        neg_half
            .rescale(unit_tb, RoundingMode::Ceil)
            .unwrap()
            .value(),
        -1
    );

    // -1/4 = -0.25
    let neg_quarter = MediaPts::new(-1, Timebase::new(1, 4).unwrap());
    assert_eq!(
        neg_quarter
            .rescale(unit_tb, RoundingMode::Floor)
            .unwrap()
            .value(),
        -1
    );
    assert_eq!(
        neg_quarter
            .rescale(unit_tb, RoundingMode::Nearest)
            .unwrap()
            .value(),
        0
    );
    assert_eq!(
        neg_quarter
            .rescale(unit_tb, RoundingMode::Ceil)
            .unwrap()
            .value(),
        0
    );

    // MediaTimeRange end calculation across timebases.
    let range = MediaTimeRange::new(
        MediaPts::new(90_000, Timebase::MPEG_90KHZ),
        MediaDuration::from_ticks_timescale(48_000, 48_000).unwrap(),
    );
    let end = range.end_pts(RoundingMode::Nearest).unwrap();
    assert_eq!(end, MediaPts::new(180_000, Timebase::MPEG_90KHZ));
}

#[test]
fn project_time_conversions_timecode_and_long_recording_accuracy() {
    // 30-minute recording at 60 fps = 108,000 frames -> exact 1,800,000,000,000 ns.
    let thirty_min = ProjectTime::new(FrameIndex::new(108_000), FrameRate::FPS_60);
    assert_eq!(
        thirty_min.to_nanoseconds(RoundingMode::Nearest).unwrap(),
        1_800_000_000_000
    );
    assert_eq!(
        thirty_min
            .to_sample_index(SampleRate::HZ_48000, RoundingMode::Nearest)
            .unwrap(),
        SampleIndex::new(1_800 * 48_000)
    );
    assert_eq!(
        thirty_min.to_timecode(),
        Timecode {
            hours: 0,
            minutes: 30,
            seconds: 0,
            frames: 0,
        }
    );
    assert_eq!(thirty_min.to_timecode().to_string(), "00:30:00:00");

    // Exact lossless roundtrip for NTSC 29.97 (30000/1001).
    let ntsc_exact = ProjectTime::new(FrameIndex::new(1_000), FrameRate::FPS_29_97);
    let ntsc_pts = ntsc_exact.to_media_pts().unwrap();
    assert_eq!(
        ProjectTime::from_media_pts(ntsc_pts, FrameRate::FPS_29_97, RoundingMode::Nearest).unwrap(),
        ntsc_exact
    );
    // 1000 frames at 30000/1001 fps = 1000 * 1001 / 30000 s = 1,601,600 samples at 48 kHz (exact).
    assert_eq!(
        ntsc_exact
            .to_sample_index(SampleRate::HZ_48000, RoundingMode::Floor)
            .unwrap(),
        SampleIndex::new(1_601_600)
    );
    assert_eq!(
        ntsc_exact
            .to_sample_index(SampleRate::HZ_48000, RoundingMode::Ceil)
            .unwrap(),
        SampleIndex::new(1_601_600)
    );
    // 1001 frames at 30000/1001 fps = 1_002_001 / 30_000 s = 1_603_201.6 samples at 48 kHz.
    let ntsc_1001 = ProjectTime::new(FrameIndex::new(1_001), FrameRate::FPS_29_97);
    assert_eq!(
        ntsc_1001
            .to_sample_index(SampleRate::HZ_48000, RoundingMode::Floor)
            .unwrap(),
        SampleIndex::new(1_603_201)
    );
    assert_eq!(
        ntsc_1001
            .to_sample_index(SampleRate::HZ_48000, RoundingMode::Nearest)
            .unwrap(),
        SampleIndex::new(1_603_202)
    );

    // Frame arithmetic & rate mismatch checks.
    assert_eq!(
        thirty_min.checked_add_frames(-108_000).unwrap(),
        ProjectTime::zero(FrameRate::FPS_60)
    );
    assert_eq!(
        ProjectTime::zero(FrameRate::FPS_60).checked_add_frames(-1),
        Err(TimeError::NegativeTime)
    );
    assert!(matches!(
        thirty_min.frame_diff(ProjectTime::zero(FrameRate::FPS_30)),
        Err(TimeError::FrameRateMismatch { .. })
    ));

    // Negative MediaPts cannot map into ProjectTime.
    assert_eq!(
        ProjectTime::from_media_pts(
            MediaPts::from_nanoseconds(-1),
            FrameRate::FPS_60,
            RoundingMode::Floor
        ),
        Err(TimeError::NegativeTime)
    );
}

#[test]
fn audio_playback_clock_latency_and_hold_states() {
    let clock = AudioPlaybackClock {
        sample_rate: SampleRate::HZ_48000,
        submitted_sample_cursor: SampleIndex::new(48_000), // 1.000s submitted
        anchor_monotonic_ns: MonotonicTimestampNs::from_nanos(10_000_000_000),
        anchor_project_pts: MediaPts::from_nanoseconds(5_000_000_000), // starts at 5.000s
        output_latency: AudioLatencySource::BackendReported {
            latency_ns: 20_000_000, // 20ms latency
        },
        state: AudioClockState::Running,
    };

    // At anchor instant: 5.000s + (1.000s - 0.020s) = 5.980s.
    let at_anchor = clock
        .evaluate_pts_at(MonotonicTimestampNs::from_nanos(10_000_000_000))
        .unwrap();
    assert_eq!(at_anchor, MediaPts::from_nanoseconds(5_980_000_000));

    // 20ms later while Running: 6.000s -> frame 360 at 60fps.
    let later_pt = clock
        .evaluate_project_time_at(
            MonotonicTimestampNs::from_nanos(10_020_000_000),
            FrameRate::FPS_60,
            RoundingMode::Nearest,
        )
        .unwrap();
    assert_eq!(
        later_pt,
        ProjectTime::new(FrameIndex::new(360), FrameRate::FPS_60)
    );

    // Calibrated buffer fallback: 960 frames @ 48kHz = exact 20ms.
    let fallback_clock = AudioPlaybackClock {
        output_latency: AudioLatencySource::CalibratedBufferFrames { buffer_frames: 960 },
        ..clock
    };
    assert_eq!(fallback_clock.effective_latency_ns().unwrap(), 20_000_000);
    assert_eq!(
        fallback_clock
            .evaluate_pts_at(MonotonicTimestampNs::from_nanos(10_000_000_000))
            .unwrap(),
        at_anchor
    );

    // Underrun / device switch / stream rebuild must freeze video clock progression.
    for hold_state in [
        AudioClockState::HeldForUnderrun,
        AudioClockState::HeldForDeviceSwitch,
        AudioClockState::HeldForStreamRebuild,
        AudioClockState::Stopped,
    ] {
        let held = AudioPlaybackClock {
            state: hold_state,
            ..clock
        };
        let evaluated = held
            .evaluate_pts_at(MonotonicTimestampNs::from_nanos(15_000_000_000))
            .unwrap();
        assert_eq!(evaluated, at_anchor);
    }

    // Early playback when submitted audio is still smaller than pipeline latency saturates at anchor.
    let startup = AudioPlaybackClock {
        submitted_sample_cursor: SampleIndex::new(240), // 5ms < 20ms latency
        ..clock
    };
    assert_eq!(
        startup
            .evaluate_pts_at(MonotonicTimestampNs::from_nanos(10_000_000_000))
            .unwrap(),
        MediaPts::from_nanoseconds(5_000_000_000)
    );

    roundtrip_ron(&clock);
    roundtrip_ron(&TransportClockPolicy::AudioMaster);
}

#[test]
fn dimensions_4k_proxy_sizing_and_nv12_frame_validation() {
    assert!(Dimensions2D::new(0, 1080).is_err());
    assert!(Dimensions2D::new(1920, 0).is_err());
    assert!(ron::from_str::<Dimensions2D>("(width: 0, height: 1080)").is_err());

    assert!(Dimensions2D::UHD_4K.is_4k_or_above());
    assert!(Dimensions2D::new(2_160, 3_840).unwrap().is_4k_or_above());
    assert!(!Dimensions2D::HD_1080P.is_4k_or_above());

    // 3840x2160 -> exact 1920x1080
    assert_eq!(
        Dimensions2D::UHD_4K
            .fit_within_even(Dimensions2D::HD_1080P)
            .unwrap(),
        Dimensions2D::HD_1080P
    );
    // 4096x2160 (DCI 4K) -> 1920 x floor_even(1012.5) = 1920x1012
    assert_eq!(
        Dimensions2D::new(4_096, 2_160)
            .unwrap()
            .fit_within_even(Dimensions2D::HD_1080P)
            .unwrap(),
        Dimensions2D::new(1_920, 1_012).unwrap()
    );
    // 2160x3840 (Portrait 4K) -> floor_even(607.5) x 1080 = 606x1080
    assert_eq!(
        Dimensions2D::new(2_160, 3_840)
            .unwrap()
            .fit_within_even(Dimensions2D::HD_1080P)
            .unwrap(),
        Dimensions2D::new(606, 1_080).unwrap()
    );

    // Valid NV12 1080p descriptor
    let nv12 = MediaFrameDescriptor {
        asset_id: AssetId::new_v4(),
        pts: MediaPts::new(3_000, Timebase::MPEG_90KHZ),
        duration: Some(MediaDuration::new(3_000, Timebase::MPEG_90KHZ)),
        dimensions: Dimensions2D::HD_1080P,
        pixel_format: PixelFormat::Nv12,
        planes: vec![
            FramePlaneLayout {
                plane_index: 0,
                width: 1_920,
                height: 1_080,
                stride_bytes: 1_920,
                offset_bytes: 0,
            },
            FramePlaneLayout {
                plane_index: 1,
                width: 960,
                height: 540,
                stride_bytes: 1_920,
                offset_bytes: 1_920 * 1_080,
            },
        ],
        color: ColorDescription::sdr_rec709(),
        ownership: FrameOwnership::PooledCpuLease {
            pool_id: 1,
            lease_id: 42,
        },
    };
    nv12.validate().expect("valid NV12 frame");
    roundtrip_ron(&nv12);

    // Reject too-small UV stride
    let mut bad_stride = nv12.clone();
    bad_stride.planes[1].stride_bytes = 960;
    assert!(matches!(
        bad_stride.validate(),
        Err(ContractValidationError::InvalidPlaneLayout { .. })
    ));

    // Reject missing UV plane
    let mut missing_plane = nv12;
    missing_plane.planes.pop();
    assert!(matches!(
        missing_plane.validate(),
        Err(ContractValidationError::InvalidPlaneLayout { .. })
    ));

    // Asset descriptor RON roundtrip
    let asset = MediaAssetDescriptor {
        id: AssetId::new_v4(),
        kind: AssetKind::Video,
        display_name: String::from("demo-capture.mp4"),
        storage: AssetStorageMode::Managed {
            relative_path: ProjectRelativePath::new("assets/recordings/screen_0001.mp4").unwrap(),
        },
        path_status: AssetPathStatus::Available,
        content_hash: ContentHash::from_bytes([0x11; 32]),
        byte_size: 4_194_304,
        duration: Some(MediaDuration::new(90_000, Timebase::MPEG_90KHZ)),
        video: Some(VideoStreamInfo {
            dimensions: Dimensions2D::HD_1080P,
            frame_rate: FrameRate::FPS_60,
            color: ColorDescription::sdr_rec709(),
            codec_name: String::from("h264"),
            has_alpha: false,
        }),
        audio: Some(AudioStreamInfo {
            sample_rate: SampleRate::HZ_48000,
            channels: 2,
            bit_depth: Some(24),
            codec_name: String::from("pcm_s24le"),
        }),
        proxy: None,
    };
    roundtrip_ron(&asset);
}

#[test]
fn recording_session_manifest_validation_and_recovery_roundtrip() {
    let screen_id = CaptureSourceId::new_v4();
    let camera_id = CaptureSourceId::new_v4();
    let sys_audio_id = CaptureSourceId::new_v4();
    let mic_id = CaptureSourceId::new_v4();

    let manifest = RecordingSessionManifest {
        schema_version: CONTRACT_SCHEMA_VERSION,
        session_id: RecordingSessionId::new_v4(),
        project_id: ProjectId::new_v4(),
        created_wall_clock_rfc3339: String::from("2026-12-30T22:00:00Z"),
        session_start_monotonic_ns: MonotonicTimestampNs::from_nanos(1_000_000_000),
        state: RecordingState::Recovered,
        sources: vec![
            RecordingSourceDescriptor {
                source_id: screen_id,
                track_kind: RecordingTrackKind::ScreenVideo,
                source_kind: CaptureSourceKind::Window,
                display_label: String::from("Primary Browser Window"),
                target_frame_rate: Some(FrameRate::FPS_60),
                dimensions: Some(Dimensions2D::HD_1080P),
                sample_rate: None,
                channels: None,
                bit_depth: None,
                codec_name: String::from("h264"),
            },
            RecordingSourceDescriptor {
                source_id: camera_id,
                track_kind: RecordingTrackKind::CameraVideo,
                source_kind: CaptureSourceKind::Camera,
                display_label: String::from("USB Camera"),
                target_frame_rate: Some(FrameRate::FPS_30),
                dimensions: Some(Dimensions2D::HD_1080P),
                sample_rate: None,
                channels: None,
                bit_depth: None,
                codec_name: String::from("h264"),
            },
            RecordingSourceDescriptor {
                source_id: sys_audio_id,
                track_kind: RecordingTrackKind::SystemAudio,
                source_kind: CaptureSourceKind::SystemAudio,
                display_label: String::from("WASAPI Loopback"),
                target_frame_rate: None,
                dimensions: None,
                sample_rate: Some(SampleRate::HZ_48000),
                channels: Some(2),
                bit_depth: Some(24),
                codec_name: String::from("pcm_s24le"),
            },
            RecordingSourceDescriptor {
                source_id: mic_id,
                track_kind: RecordingTrackKind::MicrophoneAudio,
                source_kind: CaptureSourceKind::Microphone,
                display_label: String::from("USB Microphone"),
                target_frame_rate: None,
                dimensions: None,
                sample_rate: Some(SampleRate::HZ_44100),
                channels: Some(1),
                bit_depth: Some(16),
                codec_name: String::from("pcm_s16le"),
            },
        ],
        sync_segments: vec![SyncSegmentBoundary {
            sync_segment_index: 1,
            paused_at_monotonic_ns: MonotonicTimestampNs::from_nanos(2_000_000_000),
            resumed_at_monotonic_ns: Some(MonotonicTimestampNs::from_nanos(5_000_000_000)),
            session_media_pts: MediaPts::new(90_000, Timebase::MPEG_90KHZ),
        }],
        clock_mappings: vec![ClockMappingRecord {
            source_id: screen_id,
            sync_segment_index: 0,
            session_monotonic_ns: MonotonicTimestampNs::from_nanos(1_000_000_000),
            source_pts: MediaPts::new(0, Timebase::MPEG_90KHZ),
            session_pts: MediaPts::new(0, Timebase::MPEG_90KHZ),
            measured_drift_ns: -120_000,
        }],
        video_segments: vec![RecordingSegmentRecord {
            source_id: screen_id,
            segment_index: 0,
            sync_segment_index: 0,
            session_start_pts: MediaPts::new(0, Timebase::MPEG_90KHZ),
            duration: MediaDuration::new(90_000, Timebase::MPEG_90KHZ),
            content_hash: ContentHash::from_bytes([0x22; 32]),
            relative_path: ProjectRelativePath::new("assets/recordings/screen_000000.mp4").unwrap(),
            starts_with_idr: true,
        }],
        audio_tracks: vec![
            RecordingAudioTrackRecord {
                source_id: sys_audio_id,
                relative_path: ProjectRelativePath::new("assets/recordings/system_audio.wav")
                    .unwrap(),
                sample_rate: RECORDING_AUDIO_SAMPLE_RATE,
                channels: 2,
                bit_depth: RECORDING_AUDIO_BIT_DEPTH,
                session_start_pts: MediaPts::new(0, Timebase::AUDIO_48KHZ),
                committed_samples: SampleIndex::new(48_000),
                content_hash: Some(ContentHash::from_bytes([0x33; 32])),
            },
            RecordingAudioTrackRecord {
                source_id: mic_id,
                relative_path: ProjectRelativePath::new("assets/recordings/mic.wav").unwrap(),
                sample_rate: RECORDING_AUDIO_SAMPLE_RATE,
                channels: 1,
                bit_depth: RECORDING_AUDIO_BIT_DEPTH,
                session_start_pts: MediaPts::new(0, Timebase::AUDIO_48KHZ),
                committed_samples: SampleIndex::new(48_000),
                content_hash: Some(ContentHash::from_bytes([0x44; 32])),
            },
        ],
        video_stats: vec![VideoDropStats {
            source_id: screen_id,
            frames_received: 60,
            frames_written: 59,
            frames_dropped: 1,
            max_frame_interval_ns: 33_333_333,
        }],
        quarantined_part_files: vec![
            ProjectRelativePath::new("assets/recordings/screen_000001.mp4.part").unwrap(),
        ],
    };

    manifest.validate().expect("valid recording manifest");
    roundtrip_ron(&manifest);

    // Reject non-IDR segment
    let mut non_idr = manifest.clone();
    non_idr.video_segments[0].starts_with_idr = false;
    assert!(matches!(
        non_idr.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    // Reject uncommitted `.part` path in committed video_segments
    let mut part_path = manifest.clone();
    part_path.video_segments[0].relative_path =
        ProjectRelativePath::new("assets/recordings/seg.mp4.part").unwrap();
    assert!(matches!(
        part_path.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    // Reject impossible drop stats
    let mut bad_stats = manifest;
    bad_stats.video_stats[0].frames_written = 61;
    assert!(matches!(
        bad_stats.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));
}

#[test]
fn render_snapshot_audio_mix_export_and_cache_contracts() {
    let project_id = ProjectId::new_v4();
    let revision = DocumentRevision::new(7);
    let screen_asset = AssetId::new_v4();
    let cam_asset = AssetId::new_v4();
    let hidden_asset = AssetId::new_v4();
    let screen_actor_id = ActorId::new_v4();
    let card_actor_id = ActorId::new_v4();

    let text_style = TextStyleSnapshot {
        font_family: String::from("Inter"),
        font_size_px: 28.0,
        line_height: 1.3,
        text_color: ColorRgba::WHITE,
        background_color: ColorRgba::new(0.05, 0.08, 0.14, 0.9),
    };

    let snapshot = RenderSnapshot {
        schema_version: CONTRACT_SCHEMA_VERSION,
        project_id,
        document_revision: revision,
        project_time: ProjectTime::new(FrameIndex::new(120), FrameRate::FPS_60),
        output_pts: MediaPts::new(120, FrameRate::FPS_60.frame_timebase()),
        output_dimensions: Dimensions2D::HD_1080P,
        aspect_preset: AspectPreset::Landscape16x9,
        camera: CameraSnapshot {
            position: Vec3::new(0.0, 1.5, 4.0),
            orientation: Quat::IDENTITY,
            look_at_target: Vec3::ZERO,
            projection_offset: Vec2::new(0.05, -0.02),
            focal_length_mm: 35.0,
            vertical_fov_radians: core::f32::consts::FRAC_PI_4,
            roll_radians: 0.0,
            near_plane: 0.1,
            far_plane: 200.0,
            optics: CameraOpticsSnapshot::default(),
        },
        actors: vec![
            ActorRenderItem {
                actor_id: screen_actor_id,
                visible: true,
                emphasized: true,
                opacity: 1.0,
                transform: Transform3D::IDENTITY,
                material: MaterialSnapshot::default(),
                payload: ActorRenderPayload::Screen(ScreenActorSnapshot {
                    asset_id: Some(screen_asset),
                    source_pts: Some(MediaPts::new(180_000, Timebase::MPEG_90KHZ)),
                    aspect_ratio: 16.0 / 9.0,
                    crop: NormalizedRect::FULL,
                    fit_mode: ScreenFitMode::Contain,
                    corner_radius: 0.02,
                    thickness: 0.01,
                    border_width: 0.005,
                    reflectivity: 0.15,
                }),
            },
            ActorRenderItem {
                actor_id: ActorId::new_v4(),
                visible: true,
                emphasized: false,
                opacity: 1.0,
                transform: Transform3D {
                    translation: Vec3::new(1.2, -0.6, 0.5),
                    rotation: Quat::IDENTITY,
                    scale: Vec3::splat(0.35),
                },
                material: MaterialSnapshot::default(),
                payload: ActorRenderPayload::Camera(CameraActorSnapshot {
                    asset_id: Some(cam_asset),
                    source_pts: Some(MediaPts::new(180_000, Timebase::MPEG_90KHZ)),
                    corner_radius: 0.08,
                    depth_layer: 1,
                }),
            },
            ActorRenderItem {
                actor_id: ActorId::new_v4(),
                visible: false,
                emphasized: false,
                opacity: 0.0,
                transform: Transform3D::IDENTITY,
                material: MaterialSnapshot::default(),
                payload: ActorRenderPayload::Screen(ScreenActorSnapshot {
                    asset_id: Some(hidden_asset),
                    source_pts: Some(MediaPts::new(0, Timebase::MPEG_90KHZ)),
                    aspect_ratio: 16.0 / 9.0,
                    crop: NormalizedRect::FULL,
                    fit_mode: ScreenFitMode::Cover,
                    corner_radius: 0.0,
                    thickness: 0.01,
                    border_width: 0.0,
                    reflectivity: 0.0,
                }),
            },
            ActorRenderItem {
                actor_id: ActorId::new_v4(),
                visible: true,
                emphasized: false,
                opacity: 1.0,
                transform: Transform3D::IDENTITY,
                material: MaterialSnapshot::default(),
                payload: ActorRenderPayload::Device(DeviceActorSnapshot {
                    category: DeviceCategory::BrowserWindow,
                    shell_size: Vec3::new(1.6, 1.0, 0.04),
                    screen_aspect: 16.0 / 9.0,
                    bezel_width: 0.03,
                    corner_radius: 0.03,
                    bound_screen_actor: Some(screen_actor_id),
                }),
            },
            ActorRenderItem {
                actor_id: card_actor_id,
                visible: true,
                emphasized: false,
                opacity: 1.0,
                transform: Transform3D::IDENTITY,
                material: MaterialSnapshot::default(),
                payload: ActorRenderPayload::SpatialCard(SpatialCardSnapshot {
                    title: String::from("Step 1"),
                    body: String::from("Record window and map to 3D stage"),
                    badge: Some(String::from("V1")),
                    width: 0.8,
                    height: 0.4,
                    target_dpi_scale: 2.0,
                    text_style: text_style.clone(),
                    plate_material: MaterialSnapshot::default(),
                }),
            },
            ActorRenderItem {
                actor_id: ActorId::new_v4(),
                visible: true,
                emphasized: true,
                opacity: 1.0,
                transform: Transform3D::IDENTITY,
                material: MaterialSnapshot::default(),
                payload: ActorRenderPayload::FocusCue(FocusCueSnapshot {
                    kind: FocusCueKind::HighlightBox,
                    target_actor: Some(screen_actor_id),
                    region: NormalizedRect {
                        x: 0.1,
                        y: 0.2,
                        width: 0.3,
                        height: 0.25,
                    },
                    accent_color: ColorRgba::new(0.15, 0.55, 1.0, 1.0),
                    intensity: 1.0,
                }),
            },
            ActorRenderItem {
                actor_id: ActorId::new_v4(),
                visible: true,
                emphasized: false,
                opacity: 1.0,
                transform: Transform3D::IDENTITY,
                material: MaterialSnapshot::default(),
                payload: ActorRenderPayload::Flow(FlowActorSnapshot {
                    from_actor: Some(screen_actor_id),
                    to_actor: Some(card_actor_id),
                    control_points: vec![Vec3::ZERO, Vec3::new(0.5, 0.3, 0.0), Vec3::X],
                    stroke_width: 0.01,
                    color: ColorRgba::WHITE,
                    arrow_head: true,
                    flow_phase: 0.25,
                }),
            },
        ],
        subtitles: vec![SubtitleRenderItem {
            slot: SubtitleTrackSlot::Primary,
            text: String::from("Welcome to Diora"),
            style: text_style,
            normalized_position: Vec2::new(0.5, 0.9),
            safe_margin_px: 48.0,
        }],
        effects: SpatialEffectsSnapshot {
            background_color: ColorRgba::BLACK,
            ambient_intensity: 0.8,
            quality_tier: QualityTier::PreviewStandard,
        },
    };

    roundtrip_ron(&snapshot);

    // Only the two visible media-bearing actors should produce frame requests.
    let requests = snapshot.required_media_frames(FrameRequestPurpose::Preview, true);
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].asset_id, screen_asset);
    assert_eq!(requests[1].asset_id, cam_asset);
    assert!(
        requests
            .iter()
            .all(|r| r.prefer_proxy && r.purpose == FrameRequestPurpose::Preview)
    );

    // Picking & diagnostics roundtrip
    roundtrip_ron(&PickResult {
        actor_id: Some(screen_actor_id),
        world_position: Some(Vec3::new(0.1, 0.2, 0.0)),
        ray_distance: Some(3.9),
    });
    roundtrip_ron(&RenderDiagnostics {
        frame_time_us: 8_200,
        draw_calls: 14,
        missing_assets: vec![],
        quality_tier: QualityTier::PreviewStandard,
    });

    // Independent AudioMixPlan & ExportTaskRequest / ExportTaskEvent
    let mut audio_mix = AudioMixPlan::empty(project_id, revision);
    audio_mix.clips.push(AudioClipMixItem {
        clip_id: ClipId::new_v4(),
        asset_id: AssetId::new_v4(),
        track_id: TrackId::new_v4(),
        role: AudioTrackRole::Voiceover,
        timeline_start_pts: MediaPts::new(0, Timebase::AUDIO_48KHZ),
        source_start_pts: MediaPts::new(0, Timebase::AUDIO_48KHZ),
        duration: MediaDuration::new(480_000, Timebase::AUDIO_48KHZ),
        gain_db: 0.0,
        muted: false,
        fade_in: Some(MediaDuration::new(4_800, Timebase::AUDIO_48KHZ)),
        fade_out: None,
    });
    roundtrip_ron(&audio_mix);

    let h264_profile = ExportProfile::hd_1080p_h264(FrameRate::FPS_60);
    h264_profile.validate().expect("valid H.264 MP4 profile");

    let prores_profile = ExportProfile {
        container: ExportContainer::Mov,
        video_codec: VideoCodec::ProRes4444,
        dimensions: Dimensions2D::HD_1080P,
        aspect_preset: AspectPreset::Landscape16x9,
        frame_rate: FrameRate::FPS_30,
        color: ColorDescription::sdr_rec709(),
        include_alpha: true,
        audio: ExportAudioConfig::pcm_s24le_stereo_48khz(),
    };
    prores_profile
        .validate()
        .expect("valid ProRes 4444 MOV profile");

    // Reject invalid alpha in H.264 MP4
    let mut invalid_alpha = h264_profile.clone();
    invalid_alpha.include_alpha = true;
    assert!(matches!(
        invalid_alpha.validate(),
        Err(ContractValidationError::InvalidExportProfile { .. })
    ));

    // Reject invalid codec/container pairing
    let mut invalid_pairing = prores_profile;
    invalid_pairing.container = ExportContainer::Mp4;
    assert!(matches!(
        invalid_pairing.validate(),
        Err(ContractValidationError::InvalidExportProfile { .. })
    ));

    let task_id = ExportTaskId::new_v4();
    let request = ExportTaskRequest {
        task_id,
        project_id,
        document_revision: revision,
        output_path: String::from("/tmp/out.mp4"),
        range_start: ProjectTime::zero(FrameRate::FPS_60),
        total_frames: 5_400,
        profile: h264_profile.clone(),
        audio_mix_plan: audio_mix,
    };
    roundtrip_ron(&request);

    for event in [
        ExportTaskEvent::Started {
            task_id,
            total_frames: 5_400,
            encoder_backend: VideoEncoderBackend::SoftwareOpenH264,
        },
        ExportTaskEvent::Progress {
            task_id,
            progress: ExportProgress {
                frames_rendered: 600,
                frames_encoded: 590,
                total_frames: 5_400,
                last_output_pts: Some(MediaPts::new(590, FrameRate::FPS_60.frame_timebase())),
            },
        },
        ExportTaskEvent::Cancelled {
            task_id,
            cleaned_temp_files: true,
        },
        ExportTaskEvent::Failed {
            task_id,
            kind: ExportFailureKind::EncoderUnavailable,
            message: String::from("HEVC hardware encoder unavailable"),
            cleaned_temp_files: true,
        },
        ExportTaskEvent::Completed {
            task_id,
            output_path: String::from("/tmp/out.mp4"),
            bytes_written: 12_345_678,
            total_frames: 5_400,
        },
    ] {
        roundtrip_ron(&event);
    }

    roundtrip_ron(&EncoderAvailability::Unavailable {
        reason: String::from("No hardware HEVC encoder detected"),
    });

    let cache_key = CacheFingerprintInput {
        document_revision: revision,
        asset_hashes: vec![(screen_asset, ContentHash::from_bytes([0x55; 32]))],
        font_hashes: vec![ContentHash::from_bytes([0x66; 32])],
        shader_hashes: vec![ContentHash::from_bytes([0x77; 32])],
        plugin_versions: vec![],
        dimensions: Dimensions2D::HD_1080P,
        frame_rate: FrameRate::FPS_60,
        color: ColorDescription::sdr_rec709(),
        quality_tier: QualityTier::ExportFinal,
        export_profile: Some(h264_profile),
    };
    roundtrip_ron(&cache_key);
}

#[test]
fn pts_overflow_duration_comparison_and_additional_pixel_layouts() {
    let huge = MediaPts::new(i64::MAX, Timebase::MILLISECONDS);
    assert_eq!(
        huge.rescale(Timebase::NANOSECONDS, RoundingMode::Floor),
        Err(TimeError::Overflow)
    );

    let one_sec_mpeg = MediaDuration::new(90_000, Timebase::MPEG_90KHZ);
    let one_sec_audio = MediaDuration::new(48_000, Timebase::AUDIO_48KHZ);
    assert_eq!(one_sec_mpeg.cmp_duration(one_sec_audio), Ordering::Equal);

    // Odd NV12 dimensions (1921x1081 -> UV plane 961x541, min stride 1922)
    let odd_nv12 = MediaFrameDescriptor {
        asset_id: AssetId::new_v4(),
        pts: MediaPts::zero(Timebase::MPEG_90KHZ),
        duration: None,
        dimensions: Dimensions2D::new(1_921, 1_081).unwrap(),
        pixel_format: PixelFormat::Nv12,
        planes: vec![
            FramePlaneLayout {
                plane_index: 0,
                width: 1_921,
                height: 1_081,
                stride_bytes: 1_921,
                offset_bytes: 0,
            },
            FramePlaneLayout {
                plane_index: 1,
                width: 961,
                height: 541,
                stride_bytes: 1_922,
                offset_bytes: 1_921 * 1_081,
            },
        ],
        color: ColorDescription::sdr_rec709(),
        ownership: FrameOwnership::OwnedCpuBuffer {
            byte_len: 1_921 * 1_081 + 1_922 * 541,
        },
    };
    odd_nv12.validate().expect("valid odd NV12 layout");

    // YUV420p (3 planes)
    let yuv420p = MediaFrameDescriptor {
        asset_id: AssetId::new_v4(),
        pts: MediaPts::zero(Timebase::MPEG_90KHZ),
        duration: None,
        dimensions: Dimensions2D::new(640, 360).unwrap(),
        pixel_format: PixelFormat::Yuv420p,
        planes: vec![
            FramePlaneLayout {
                plane_index: 0,
                width: 640,
                height: 360,
                stride_bytes: 640,
                offset_bytes: 0,
            },
            FramePlaneLayout {
                plane_index: 1,
                width: 320,
                height: 180,
                stride_bytes: 320,
                offset_bytes: 640 * 360,
            },
            FramePlaneLayout {
                plane_index: 2,
                width: 320,
                height: 180,
                stride_bytes: 320,
                offset_bytes: 640 * 360 + 320 * 180,
            },
        ],
        color: ColorDescription::sdr_rec709(),
        ownership: FrameOwnership::NativeGpuInteropToken { surface_token: 7 },
    };
    yuv420p.validate().expect("valid YUV420p layout");

    // Mismatched plane_index must be rejected
    let mut bad_idx = yuv420p;
    bad_idx.planes[2].plane_index = 9;
    assert!(matches!(
        bad_idx.validate(),
        Err(ContractValidationError::InvalidPlaneLayout { .. })
    ));

    // RGBA8 (1 plane, stride >= width * 4)
    let rgba = MediaFrameDescriptor {
        asset_id: AssetId::new_v4(),
        pts: MediaPts::zero(Timebase::NANOSECONDS),
        duration: None,
        dimensions: Dimensions2D::new(256, 128).unwrap(),
        pixel_format: PixelFormat::Rgba8UnormSrgb,
        planes: vec![FramePlaneLayout {
            plane_index: 0,
            width: 256,
            height: 128,
            stride_bytes: 256 * 4,
            offset_bytes: 0,
        }],
        color: ColorDescription::srgb_full(),
        ownership: FrameOwnership::OwnedCpuBuffer {
            byte_len: 256 * 128 * 4,
        },
    };
    rgba.validate().expect("valid RGBA8 layout");

    // Transform3D matrix evaluation check
    let t = Transform3D {
        translation: Vec3::new(2.0, 3.0, 4.0),
        rotation: Quat::IDENTITY,
        scale: Vec3::new(2.0, 2.0, 2.0),
    };
    let transformed = t.to_mat4().transform_point3(Vec3::new(1.0, 0.5, -1.0));
    assert_eq!(transformed, Vec3::new(4.0, 4.0, 2.0));
}

#[test]
fn recording_manifest_rejects_duplicate_and_unknown_sources() {
    let source_id = CaptureSourceId::new_v4();
    let unknown_id = CaptureSourceId::new_v4();
    let source = RecordingSourceDescriptor {
        source_id,
        track_kind: RecordingTrackKind::ScreenVideo,
        source_kind: CaptureSourceKind::Display,
        display_label: String::from("Display 1"),
        target_frame_rate: Some(FrameRate::FPS_30),
        dimensions: Some(Dimensions2D::HD_1080P),
        sample_rate: None,
        channels: None,
        bit_depth: None,
        codec_name: String::from("h264"),
    };

    let dup_manifest = RecordingSessionManifest {
        schema_version: CONTRACT_SCHEMA_VERSION,
        session_id: RecordingSessionId::new_v4(),
        project_id: ProjectId::new_v4(),
        created_wall_clock_rfc3339: String::from("2026-12-30T22:00:00Z"),
        session_start_monotonic_ns: MonotonicTimestampNs::from_nanos(100),
        state: RecordingState::Recording,
        sources: vec![source.clone(), source.clone()],
        sync_segments: vec![],
        clock_mappings: vec![],
        video_segments: vec![],
        audio_tracks: vec![],
        video_stats: vec![],
        quarantined_part_files: vec![],
    };
    assert!(matches!(
        dup_manifest.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    let unknown_mapping_manifest = RecordingSessionManifest {
        schema_version: CONTRACT_SCHEMA_VERSION,
        session_id: RecordingSessionId::new_v4(),
        project_id: ProjectId::new_v4(),
        created_wall_clock_rfc3339: String::from("2026-12-30T22:00:00Z"),
        session_start_monotonic_ns: MonotonicTimestampNs::from_nanos(100),
        state: RecordingState::Recording,
        sources: vec![source],
        sync_segments: vec![],
        clock_mappings: vec![ClockMappingRecord {
            source_id: unknown_id,
            sync_segment_index: 0,
            session_monotonic_ns: MonotonicTimestampNs::from_nanos(100),
            source_pts: MediaPts::zero(Timebase::MPEG_90KHZ),
            session_pts: MediaPts::zero(Timebase::MPEG_90KHZ),
            measured_drift_ns: 0,
        }],
        video_segments: vec![],
        audio_tracks: vec![],
        video_stats: vec![],
        quarantined_part_files: vec![],
    };
    assert!(matches!(
        unknown_mapping_manifest.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));
}

#[test]
fn project_relative_path_rejects_escape_and_unsafe_forms() {
    for valid in [
        "manifest.ron",
        "assets/recordings/screen_000000.mp4",
        ".cache/proxies/video_1080p.mp4",
        "assets/video/demo..v2.mp4",
    ] {
        let p = ProjectRelativePath::new(valid).expect("valid project-relative path");
        assert_eq!(p.as_str(), valid);
        roundtrip_ron(&p);
    }

    for invalid in [
        "",
        "   ",
        " assets/a.mp4",
        "assets/a.mp4 ",
        "../../outside.mp4",
        "assets/../outside.mp4",
        "assets/./a.mp4",
        ".",
        "..",
        "/etc/passwd",
        "assets/recordings/",
        "assets//a.mp4",
        r"assets\recordings\a.mp4",
        r"..\outside.mp4",
        "C:/Users/secret.mp4",
        "C:secret.mp4",
        "assets/clip.mp4:stream",
        "assets/\0hidden.mp4",
        "assets/\nnewline.mp4",
    ] {
        assert!(
            matches!(
                ProjectRelativePath::new(invalid),
                Err(ContractValidationError::InvalidRelativePath { .. })
            ),
            "expected {invalid:?} to be rejected"
        );
        let ron_str = ron::to_string(invalid).unwrap();
        assert!(
            ron::from_str::<ProjectRelativePath>(&ron_str).is_err(),
            "expected RON deserialization of {invalid:?} to fail"
        );
    }

    // Tampered Managed asset RON must fail deserialization immediately.
    let tampered = r#"Managed(relative_path: "../../outside.mp4")"#;
    assert!(ron::from_str::<AssetStorageMode>(tampered).is_err());
}

#[test]
fn recording_manifest_enforces_source_track_sync_and_audio_format_invariants() {
    let screen_id = CaptureSourceId::new_v4();
    let mic_id = CaptureSourceId::new_v4();

    let base_manifest = RecordingSessionManifest {
        schema_version: CONTRACT_SCHEMA_VERSION,
        session_id: RecordingSessionId::new_v4(),
        project_id: ProjectId::new_v4(),
        created_wall_clock_rfc3339: String::from("2026-12-30T22:00:00Z"),
        session_start_monotonic_ns: MonotonicTimestampNs::from_nanos(1_000),
        state: RecordingState::Recording,
        sources: vec![
            RecordingSourceDescriptor {
                source_id: screen_id,
                track_kind: RecordingTrackKind::ScreenVideo,
                source_kind: CaptureSourceKind::Window,
                display_label: String::from("Browser"),
                target_frame_rate: Some(FrameRate::FPS_60),
                dimensions: Some(Dimensions2D::HD_1080P),
                sample_rate: None,
                channels: None,
                bit_depth: None,
                codec_name: String::from("h264"),
            },
            RecordingSourceDescriptor {
                source_id: mic_id,
                track_kind: RecordingTrackKind::MicrophoneAudio,
                source_kind: CaptureSourceKind::Microphone,
                display_label: String::from("Mic"),
                target_frame_rate: None,
                dimensions: None,
                sample_rate: Some(SampleRate::HZ_44100),
                channels: Some(1),
                bit_depth: Some(16),
                codec_name: String::from("pcm_s16le"),
            },
        ],
        sync_segments: vec![],
        clock_mappings: vec![ClockMappingRecord {
            source_id: screen_id,
            sync_segment_index: 0,
            session_monotonic_ns: MonotonicTimestampNs::from_nanos(1_000),
            source_pts: MediaPts::zero(Timebase::MPEG_90KHZ),
            session_pts: MediaPts::zero(Timebase::MPEG_90KHZ),
            measured_drift_ns: 0,
        }],
        video_segments: vec![RecordingSegmentRecord {
            source_id: screen_id,
            segment_index: 0,
            sync_segment_index: 0,
            session_start_pts: MediaPts::zero(Timebase::MPEG_90KHZ),
            duration: MediaDuration::new(90_000, Timebase::MPEG_90KHZ),
            content_hash: ContentHash::from_bytes([0x10; 32]),
            relative_path: ProjectRelativePath::new("assets/recordings/screen_0.mp4").unwrap(),
            starts_with_idr: true,
        }],
        audio_tracks: vec![RecordingAudioTrackRecord {
            source_id: mic_id,
            relative_path: ProjectRelativePath::new("assets/recordings/mic.wav").unwrap(),
            sample_rate: RECORDING_AUDIO_SAMPLE_RATE,
            channels: 1,
            bit_depth: RECORDING_AUDIO_BIT_DEPTH,
            session_start_pts: MediaPts::zero(Timebase::AUDIO_48KHZ),
            committed_samples: SampleIndex::new(48_000),
            content_hash: Some(ContentHash::from_bytes([0x20; 32])),
        }],
        video_stats: vec![],
        quarantined_part_files: vec![],
    };
    base_manifest.validate().expect("valid base manifest");

    // 1. Contradictory source_kind / track_kind pairings must be rejected.
    for (track_kind, source_kind) in [
        (
            RecordingTrackKind::ScreenVideo,
            CaptureSourceKind::Microphone,
        ),
        (RecordingTrackKind::ScreenVideo, CaptureSourceKind::Camera),
        (RecordingTrackKind::CameraVideo, CaptureSourceKind::Display),
        (
            RecordingTrackKind::SystemAudio,
            CaptureSourceKind::Microphone,
        ),
        (
            RecordingTrackKind::MicrophoneAudio,
            CaptureSourceKind::SystemAudio,
        ),
    ] {
        let mut m = base_manifest.clone();
        m.sources[0].track_kind = track_kind;
        m.sources[0].source_kind = source_kind;
        assert!(
            matches!(
                m.validate(),
                Err(ContractValidationError::InvalidRecordingManifest { .. })
            ),
            "expected ({track_kind:?}, {source_kind:?}) mismatch to be rejected"
        );
    }

    // 2. Dangling sync_segment_index when sync_segments is empty must be rejected.
    let mut bad_mapping_sync = base_manifest.clone();
    bad_mapping_sync.clock_mappings[0].sync_segment_index = 99;
    assert!(matches!(
        bad_mapping_sync.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    let mut bad_seg_sync = base_manifest.clone();
    bad_seg_sync.video_segments[0].sync_segment_index = 1;
    assert!(matches!(
        bad_seg_sync.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    // Unresumed pause boundary allows segment 0 but not segment 1.
    let mut unresumed = base_manifest.clone();
    unresumed.sync_segments.push(SyncSegmentBoundary {
        sync_segment_index: 1,
        paused_at_monotonic_ns: MonotonicTimestampNs::from_nanos(2_000),
        resumed_at_monotonic_ns: None,
        session_media_pts: MediaPts::new(90_000, Timebase::MPEG_90KHZ),
    });
    unresumed.validate().expect("segment 0 valid while paused");
    unresumed.video_segments[0].sync_segment_index = 1;
    assert!(matches!(
        unresumed.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    // Resumed boundary makes segment 1 valid; non-contiguous or inverted timestamps fail.
    let mut resumed = base_manifest.clone();
    resumed.sync_segments.push(SyncSegmentBoundary {
        sync_segment_index: 1,
        paused_at_monotonic_ns: MonotonicTimestampNs::from_nanos(2_000),
        resumed_at_monotonic_ns: Some(MonotonicTimestampNs::from_nanos(3_000)),
        session_media_pts: MediaPts::new(90_000, Timebase::MPEG_90KHZ),
    });
    resumed.clock_mappings[0].sync_segment_index = 1;
    resumed.video_segments[0].sync_segment_index = 1;
    resumed.validate().expect("resumed segment 1 valid");

    let mut inverted_resume = resumed.clone();
    inverted_resume.sync_segments[0].resumed_at_monotonic_ns =
        Some(MonotonicTimestampNs::from_nanos(1_500));
    assert!(matches!(
        inverted_resume.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    let mut bad_boundary_index = base_manifest.clone();
    bad_boundary_index.sync_segments.push(SyncSegmentBoundary {
        sync_segment_index: 2,
        paused_at_monotonic_ns: MonotonicTimestampNs::from_nanos(2_000),
        resumed_at_monotonic_ns: Some(MonotonicTimestampNs::from_nanos(3_000)),
        session_media_pts: MediaPts::new(90_000, Timebase::MPEG_90KHZ),
    });
    assert!(matches!(
        bad_boundary_index.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    // 3. Written WAV recording tracks must enforce 48 kHz / 24-bit and finalized path.
    let mut wrong_rate = base_manifest.clone();
    wrong_rate.audio_tracks[0].sample_rate = SampleRate::HZ_44100;
    assert!(matches!(
        wrong_rate.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    let mut wrong_bits = base_manifest.clone();
    wrong_bits.audio_tracks[0].bit_depth = 16;
    assert!(matches!(
        wrong_bits.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    let mut part_audio = base_manifest.clone();
    part_audio.audio_tracks[0].relative_path =
        ProjectRelativePath::new("assets/recordings/mic.wav.part").unwrap();
    assert!(matches!(
        part_audio.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));

    // 4. Quarantined part files must end with .part.
    let mut bad_quarantine = base_manifest;
    bad_quarantine
        .quarantined_part_files
        .push(ProjectRelativePath::new("assets/recordings/committed.mp4").unwrap());
    assert!(matches!(
        bad_quarantine.validate(),
        Err(ContractValidationError::InvalidRecordingManifest { .. })
    ));
}

#[test]
fn export_profile_enforces_aspect_preset_and_even_dimensions() {
    let mut mismatched = ExportProfile::hd_1080p_h264(FrameRate::FPS_60);
    mismatched.aspect_preset = AspectPreset::Portrait9x16;
    assert!(matches!(
        mismatched.validate(),
        Err(ContractValidationError::InvalidExportProfile { .. })
    ));

    let mut portrait_ok = ExportProfile::hd_1080p_h264(FrameRate::FPS_30);
    portrait_ok.dimensions = Dimensions2D::PORTRAIT_1080P;
    portrait_ok.aspect_preset = AspectPreset::Portrait9x16;
    portrait_ok.validate().expect("1080x1920 matches 9:16");

    let mut square_ok = ExportProfile::hd_1080p_h264(FrameRate::FPS_30);
    square_ok.dimensions = Dimensions2D::SQUARE_1080;
    square_ok.aspect_preset = AspectPreset::Square1x1;
    square_ok.validate().expect("1080x1080 matches 1:1");

    // Odd 1:1 dimensions fail 4:2:0 H.264/HEVC validation.
    let mut odd_h264 = square_ok;
    odd_h264.dimensions = Dimensions2D::new(1_081, 1_081).unwrap();
    assert!(matches!(
        odd_h264.validate(),
        Err(ContractValidationError::InvalidExportProfile { .. })
    ));

    // ProRes 4444 (4:4:4:4) MOV allows odd square dimensions when aspect ratio matches.
    let odd_prores = ExportProfile {
        container: ExportContainer::Mov,
        video_codec: VideoCodec::ProRes4444,
        dimensions: Dimensions2D::new(1_081, 1_081).unwrap(),
        aspect_preset: AspectPreset::Square1x1,
        frame_rate: FrameRate::FPS_30,
        color: ColorDescription::sdr_rec709(),
        include_alpha: true,
        audio: ExportAudioConfig::pcm_s24le_stereo_48khz(),
    };
    odd_prores.validate().expect("valid odd ProRes 4444 square");
}

#[test]
fn fit_within_even_rejects_degenerate_aspect_ratios_instead_of_stretching() {
    assert_eq!(
        Dimensions2D::new(3_840, 1)
            .unwrap()
            .fit_within_even(Dimensions2D::HD_1080P),
        Err(ContractValidationError::InvalidDimensions {
            width: 1_920,
            height: 0,
        })
    );
    assert_eq!(
        Dimensions2D::new(1, 3_840)
            .unwrap()
            .fit_within_even(Dimensions2D::HD_1080P),
        Err(ContractValidationError::InvalidDimensions {
            width: 0,
            height: 1_080,
        })
    );
    assert_eq!(
        Dimensions2D::new(100, 1)
            .unwrap()
            .fit_within_even(Dimensions2D::HD_1080P),
        Err(ContractValidationError::InvalidDimensions {
            width: 100,
            height: 0,
        })
    );
    assert!(matches!(
        Dimensions2D::UHD_4K.fit_within_even(Dimensions2D::new(1_920, 1).unwrap()),
        Err(ContractValidationError::InvalidDimensions { .. })
    ));
}
