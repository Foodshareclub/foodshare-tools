//! Exit codes for CLI commands.

/// Successful execution
pub const SUCCESS: i32 = 0;
/// General failure
pub const FAILURE: i32 = 1;
/// Validation error
pub const VALIDATION_ERROR: i32 = 2;
/// Configuration error
pub const CONFIG_ERROR: i32 = 3;
/// Git error
pub const GIT_ERROR: i32 = 4;
/// Security error
pub const SECURITY_ERROR: i32 = 5;
/// Command timed out
pub const TIMEOUT: i32 = 124;
/// Command not found
pub const COMMAND_NOT_FOUND: i32 = 127;
