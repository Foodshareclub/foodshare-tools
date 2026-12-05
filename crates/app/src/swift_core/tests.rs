//! Unit tests for the swift_core module.

    use super::*;

    #[test]
    fn test_swift_android_target_sdk_id() {
        assert_eq!(
            SwiftAndroidTarget::Arm64.sdk_id(24),
            "aarch64-unknown-linux-android24"
        );
        assert_eq!(
            SwiftAndroidTarget::X86_64.sdk_id(24),
            "x86_64-unknown-linux-android24"
        );
    }

    #[test]
    fn test_swift_android_target_jni_arch() {
        assert_eq!(SwiftAndroidTarget::Arm64.jni_arch(), "arm64-v8a");
        assert_eq!(SwiftAndroidTarget::X86_64.jni_arch(), "x86_64");
    }

    #[test]
    fn test_build_config_default() {
        let config = BuildConfig::default();
        assert_eq!(config.api_level, DEFAULT_API_LEVEL);
        assert_eq!(config.configuration, "debug");
        assert!(!config.static_stdlib); // Matches shell script
        assert!(config.android_project_dir.is_none());
    }

    #[test]
    fn test_all_targets() {
        let targets = SwiftAndroidTarget::all();
        assert_eq!(targets.len(), 2);
        assert!(targets.contains(&SwiftAndroidTarget::Arm64));
        assert!(targets.contains(&SwiftAndroidTarget::X86_64));
    }

    #[test]
    fn test_target_display_names() {
        assert_eq!(SwiftAndroidTarget::Arm64.display_name(), "ARM64");
        assert_eq!(SwiftAndroidTarget::X86_64.display_name(), "x86_64");
    }
