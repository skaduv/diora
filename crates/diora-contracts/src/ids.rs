use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

use crate::error::ContractValidationError;

/// Current schema version of `diora-contracts` serialized structures.
pub const CONTRACT_SCHEMA_VERSION: FormatVersion = FormatVersion::new(1, 0);

/// Semantic major/minor version for versioned `.diora` files and cross-engine manifests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FormatVersion {
    pub major: u16,
    pub minor: u16,
}

impl FormatVersion {
    /// Creates a new `FormatVersion`.
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }
}

impl fmt::Display for FormatVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

macro_rules! define_uuid_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(
            Debug,
            Clone,
            Copy,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            Hash,
            Serialize,
            Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Generates a new random v4 identifier.
            #[must_use]
            pub fn new_v4() -> Self {
                Self(Uuid::new_v4())
            }

            /// Wraps an existing UUID.
            #[must_use]
            pub const fn from_uuid(uuid: Uuid) -> Self {
                Self(uuid)
            }

            /// Returns the underlying UUID.
            #[must_use]
            pub const fn as_uuid(self) -> Uuid {
                self.0
            }

            /// Parses a hyphenated or simple UUID string.
            pub fn parse_str(input: &str) -> Result<Self, uuid::Error> {
                Uuid::parse_str(input).map(Self)
            }
        }

        impl From<Uuid> for $name {
            fn from(value: Uuid) -> Self {
                Self(value)
            }
        }

        impl From<$name> for Uuid {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::parse_str(s)
            }
        }
    };
}

define_uuid_id!(
    /// Stable identifier for a `.diora` project.
    ProjectId
);
define_uuid_id!(
    /// Stable identifier for an imported or recorded media asset.
    AssetId
);
define_uuid_id!(
    /// Stable identifier for a single desktop/camera/audio recording session.
    RecordingSessionId
);
define_uuid_id!(
    /// Stable identifier for an independent capture source within a recording session.
    CaptureSourceId
);
define_uuid_id!(
    /// Stable identifier for a spatial actor on the 3D stage.
    ActorId
);
define_uuid_id!(
    /// Stable identifier for a timeline track.
    TrackId
);
define_uuid_id!(
    /// Stable identifier for a clip on the timeline.
    ClipId
);
define_uuid_id!(
    /// Stable identifier for a V1 reusable Blueprint template.
    BlueprintId
);
define_uuid_id!(
    /// Stable identifier for an offline video export task.
    ExportTaskId
);
define_uuid_id!(
    /// Stable identifier for an undoable document command transaction.
    TransactionId
);

/// Monotonically increasing revision number of a project document.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct DocumentRevision(u64);

impl DocumentRevision {
    /// Initial document revision before any commands are committed.
    pub const INITIAL: Self = Self(0);

    /// Creates a revision from a raw counter value.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the raw counter value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// Returns the next revision, or `None` on overflow.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
}

impl fmt::Display for DocumentRevision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "rev:{}", self.0)
    }
}

/// 256-bit BLAKE3 content fingerprint for assets, recording segments, and cache keys.
///
/// Serializes as a 64-character lowercase hexadecimal string for readable RON manifests.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    /// Length of the encoded hexadecimal representation in ASCII bytes.
    pub const HEX_LEN: usize = 64;

    /// Constructs a content hash from raw 32-byte BLAKE3 output.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Returns the raw 32-byte digest.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Encodes the digest as a 64-character lowercase hexadecimal string.
    #[must_use]
    pub fn to_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(Self::HEX_LEN);
        for &byte in &self.0 {
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
        out
    }

    /// Parses a 64-character hexadecimal string into a `ContentHash`.
    pub fn from_hex(input: &str) -> Result<Self, ContractValidationError> {
        let raw = input.as_bytes();
        if raw.len() != Self::HEX_LEN {
            return Err(ContractValidationError::InvalidContentHash {
                reason: format!(
                    "expected {} hex characters, got {}",
                    Self::HEX_LEN,
                    raw.len()
                ),
            });
        }

        let mut bytes = [0u8; 32];
        let (chunks, remainder) = raw.as_chunks::<2>();
        debug_assert!(remainder.is_empty());
        for (idx, chunk) in chunks.iter().enumerate() {
            let hi = decode_hex_nibble(chunk[0]).ok_or_else(|| {
                ContractValidationError::InvalidContentHash {
                    reason: format!("invalid hex character at offset {}", idx * 2),
                }
            })?;
            let lo = decode_hex_nibble(chunk[1]).ok_or_else(|| {
                ContractValidationError::InvalidContentHash {
                    reason: format!("invalid hex character at offset {}", idx * 2 + 1),
                }
            })?;
            bytes[idx] = (hi << 4) | lo;
        }
        Ok(Self(bytes))
    }
}

const fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

impl From<[u8; 32]> for ContentHash {
    fn from(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl fmt::Debug for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentHash({})", self.to_hex())
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl FromStr for ContentHash {
    type Err = ContractValidationError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_hex(s)
    }
}

impl Serialize for ContentHash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let hex = String::deserialize(deserializer)?;
        Self::from_hex(&hex).map_err(serde::de::Error::custom)
    }
}

/// Lexically validated forward-slash relative path rooted inside a `.diora` project package.
///
/// Rejects empty strings, leading/trailing whitespace, control/NUL characters, backslashes,
/// drive/ADS colons, leading/trailing slashes, empty path segments, `.`, and `..` on both
/// construction and deserialization.
///
/// Note: File-system I/O layers (`diora-document`, `diora-media`) must still verify at open/write
/// time that canonicalized paths (including symlink resolution) remain within the project root.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct ProjectRelativePath(String);

impl ProjectRelativePath {
    /// Creates a validated `ProjectRelativePath`.
    pub fn new(path: impl Into<String>) -> Result<Self, ContractValidationError> {
        let path = path.into();
        validate_project_relative_path(&path)?;
        Ok(Self(path))
    }

    /// Returns the normalized relative path string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` if the path ends with `suffix`.
    #[must_use]
    pub fn ends_with(&self, suffix: &str) -> bool {
        self.0.ends_with(suffix)
    }
}

fn validate_project_relative_path(path: &str) -> Result<(), ContractValidationError> {
    if path.is_empty() {
        return Err(ContractValidationError::InvalidRelativePath {
            reason: String::from("path must not be empty"),
        });
    }
    if path != path.trim() {
        return Err(ContractValidationError::InvalidRelativePath {
            reason: String::from("path must not have leading or trailing whitespace"),
        });
    }
    if path.chars().any(char::is_control) {
        return Err(ContractValidationError::InvalidRelativePath {
            reason: String::from("path must not contain control or NUL characters"),
        });
    }
    if path.contains('\\') {
        return Err(ContractValidationError::InvalidRelativePath {
            reason: String::from("path must use forward slashes '/' rather than '\\'"),
        });
    }
    if path.starts_with('/') || path.ends_with('/') {
        return Err(ContractValidationError::InvalidRelativePath {
            reason: String::from("path must be relative without leading or trailing '/'"),
        });
    }

    for segment in path.split('/') {
        if segment.is_empty() {
            return Err(ContractValidationError::InvalidRelativePath {
                reason: String::from("path must not contain empty segments ('//')"),
            });
        }
        if segment == "." || segment == ".." {
            return Err(ContractValidationError::InvalidRelativePath {
                reason: format!("path must not contain traversal segment {segment:?}"),
            });
        }
        if segment.contains(':') {
            return Err(ContractValidationError::InvalidRelativePath {
                reason: format!("path segment {segment:?} must not contain ':'"),
            });
        }
    }

    Ok(())
}

impl AsRef<str> for ProjectRelativePath {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl From<ProjectRelativePath> for String {
    fn from(value: ProjectRelativePath) -> Self {
        value.0
    }
}

impl TryFrom<String> for ProjectRelativePath {
    type Error = ContractValidationError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for ProjectRelativePath {
    type Error = ContractValidationError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl fmt::Display for ProjectRelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for ProjectRelativePath {
    type Err = ContractValidationError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}
