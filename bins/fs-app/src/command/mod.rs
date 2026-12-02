//! Per-command handlers for the `fs-app` CLI.
//!
//! One module per command (or per concern inside a command), grouped by
//! what each group does: build/run, verify, release-like maintenance, and
//! the Swift-for-Android tools. Every module is under 400 lines and holds
//! exactly one command's handlers plus the action enum that configures it.

pub mod analyze;
pub mod build;
pub mod commit_msg;
pub mod doctor;
pub mod deps;
pub mod emulator;
pub mod format;
pub mod lint;
pub mod migrations;
pub mod project;
pub mod protect;
pub mod run;
pub mod secrets;
pub mod shared;
pub mod swift;
pub mod supabase;
pub mod supabase_auth;
pub mod verify;
