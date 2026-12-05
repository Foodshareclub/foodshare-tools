//! Unit tests for the build module.

use super::*;


    fn layout() -> Layout {
        Layout::new("/tmp/app")
    }

    #[test]
    fn test_layout_paths() {
        let layout = layout();
        assert!(layout.project().ends_with("Darwin/FoodShare.xcodeproj"));
        assert!(
            layout
                .app_bundle(Configuration::Debug)
                .ends_with("Debug-iphonesimulator/FoodShare.app")
        );
        assert!(layout.android_dir.ends_with("Android"));
    }

    #[test]
    fn test_configuration_names() {
        assert_eq!(Configuration::Debug.name(), "Debug");
        assert_eq!(Configuration::Release.name(), "Release");
    }

    #[test]
    fn test_variant_tasks() {
        assert_eq!(Variant::Debug.task(), "assembleDebug");
        assert_eq!(Variant::Release.task(), "assembleRelease");
    }

    #[test]
    fn test_clean_artifacts_of_a_missing_tree_is_empty() {
        let dir = tempfile::tempdir().expect("temp dir");
        let layout = Layout::new(dir.path());
        assert!(clean_artifacts(&layout).is_empty());
    }

    #[tokio::test]
    async fn test_build_android_without_the_project_succeeds() {
        let dir = tempfile::tempdir().expect("temp dir");
        let layout = Layout::new(dir.path());
        let outcome = build_android(&layout, Variant::Debug).await;
        assert!(outcome.success);
    }
