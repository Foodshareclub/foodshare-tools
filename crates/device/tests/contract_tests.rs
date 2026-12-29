//! Contract tests for `foodshare-device`.

use foodshare_device::{DeviceState, Emulator, Simulator};

#[test]
fn test_shutdown_simulator_returns_failure_for_invalid_input() {
    let res = foodshare_device::shutdown_simulator("invalid-id");
    assert!(
        !matches!(res, Ok(ref r) if r.success),
        "expected failure, got {res:?}"
    );
}

#[test]
fn test_erase_simulator_returns_failure_for_invalid_input() {
    let res = foodshare_device::erase_simulator("invalid-id");
    assert!(
        !matches!(res, Ok(ref r) if r.success),
        "expected failure, got {res:?}"
    );
}

#[test]
fn test_shutdown_emulator_returns_failure_for_invalid_input() {
    let res = foodshare_device::shutdown_emulator("invalid-serial");
    assert!(
        !matches!(res, Ok(ref r) if r.success),
        "expected failure, got {res:?}"
    );
}

// We do not add tests for logcat/clear_logcat here because they hang due to
// `adb` waiting for input if the device is not connected, despite the command
// being designed to fail.

#[test]
fn test_emulator_struct() {
    let e = Emulator {
        serial: "emulator-1234".to_string(),
        model: Some("Pixel_7".to_string()),
        state: DeviceState::Booted,
    };
    assert_eq!(e.serial, "emulator-1234");
    assert_eq!(e.model, Some("Pixel_7".to_string()));
    assert_eq!(e.state, DeviceState::Booted);
}

#[test]
fn test_simulator_struct() {
    let s = Simulator {
        udid: "ABCD-1234".to_string(),
        name: "iPhone 16".to_string(),
        runtime: "iOS-18-0".to_string(),
        state: DeviceState::Shutdown,
        is_available: true,
    };
    assert_eq!(s.udid, "ABCD-1234");
    assert_eq!(s.name, "iPhone 16");
    assert_eq!(s.runtime, "iOS-18-0");
    assert_eq!(s.state, DeviceState::Shutdown);
    assert!(s.is_available);
}
