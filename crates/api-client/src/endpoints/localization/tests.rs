//! Unit tests for the localization endpoint types.

use super::types::*;
use serde_json;

#[test]
fn test_service_info_deserialize() {
    let json = r#"{
        "success": true,
        "service": "localization",
        "version": "2.1.0",
        "endpoints": [
            { "path": "/localization", "method": "GET", "description": "UI strings" }
        ],
        "supportedLocales": ["en", "de", "fr"]
    }"#;

    let info: LocalizationServiceInfo = serde_json::from_str(json).unwrap();
    assert!(info.success);
    assert_eq!(info.service, "localization");
    assert_eq!(info.supported_locales.len(), 3);
}
