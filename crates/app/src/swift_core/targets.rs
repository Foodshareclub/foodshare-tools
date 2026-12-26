//! The [`SwiftAndroidTarget`] enum and the default Android API level.

/// Default Android API level for Swift SDK (matches Swift 6.2 SDK)
pub const DEFAULT_API_LEVEL: u8 = 24;

/// Target architecture for Swift cross-compilation
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SwiftAndroidTarget {
    /// ARM64 for physical Android devices
    Arm64,
    /// `x86_64` for Android emulator
    X86_64,
}

impl SwiftAndroidTarget {
    /// Get the Swift SDK identifier for Swift 6.2
    #[must_use]
    pub fn sdk_id(&self, api_level: u8) -> String {
        match self {
            Self::Arm64 => format!("aarch64-unknown-linux-android{api_level}"),
            Self::X86_64 => format!("x86_64-unknown-linux-android{api_level}"),
        }
    }

    /// Get the JNI library architecture directory name
    #[must_use]
    pub fn jni_arch(&self) -> &'static str {
        match self {
            Self::Arm64 => "arm64-v8a",
            Self::X86_64 => "x86_64",
        }
    }

    /// Get display name
    #[must_use]
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Arm64 => "ARM64",
            Self::X86_64 => "x86_64",
        }
    }

    /// Get all supported targets
    #[must_use]
    pub fn all() -> &'static [SwiftAndroidTarget] {
        &[SwiftAndroidTarget::Arm64, SwiftAndroidTarget::X86_64]
    }
}
