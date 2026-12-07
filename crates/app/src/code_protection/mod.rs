//! Code Protection System - Enterprise-grade safety for code modifications
//!
//! This module provides comprehensive protection against accidental code loss:
//!
//! ## Safety Layers
//!
//! 1. **Snapshots**: Full file content backup before any operation
//! 2. **Verification**: Build check after modifications to catch breakage early
//! 3. **Interactive Approval**: Show diff and require explicit confirmation
//! 4. **Rollback**: One-command recovery to any previous state
//! 5. **Protected Paths**: Exclude critical files from auto-modification
//! 6. **Operation History**: Complete audit trail with undo capability
//! 7. **Commit Guard**: Verify exactly what will be committed
//! 8. **Push Guard**: Verify what will be pushed before it leaves local
//!
//! ## Recovery Commands
//!
//! ```bash
//! # List all snapshots
//! fs-app protect list
//!
//! # Restore from latest snapshot
//! fs-app protect restore --latest
//!
//! # Restore specific file from snapshot
//! fs-app protect restore --snapshot <id> --file <path>
//!
//! # Show what would be committed
//! fs-app protect commit-guard
//!
//! # Show what would be pushed
//! fs-app protect push-guard
//! ```
//!
//! ## Module layout
//!
//! The original god-file was split into per-concern modules. The public
//! API is unchanged: everything below is re-exported flat from this
//! module, so `fs_app::code_protection::{...}` keeps working.
//!
//! | File | Concern | Contents |
//! |------|---------|----------|
//! | `rule.rs` | rule | `ProtectionConfig` (protected paths, exclude patterns, retention limits, data dir) |
//! | `quarantine.rs` | quarantine | snapshot system: `Snapshot`, `SnapshotTrigger`, `FileSnapshot`, `SnapshotManager`, `SnapshotIndexEntry`, `RestoreResult` |
//! | `detector.rs` | detector | build verification (`verify_build`, `BuildVerification`) and interactive approval (`get_interactive_approval`, `FileChange`, `ChangeType`, `ApprovalDecision`) |
//! | `guard.rs` | guards | `CommitGuard`, `PushGuard` and their pending/commit types (`PendingCommit`, `StagedFile`, `CommitVerification`, `PendingPush`, `CommitSummary`) |
//! | `history.rs` | audit | `OperationRecord`, `OperationType`, `OperationHistory` |
//! | `print.rs` | output | print helpers: `print_pending_commit`, `print_pending_push`, `print_snapshot_list`, `print_restore_result` |
//! | `util.rs` | shared | `generate_snapshot_id`, `compute_hash`, `get_head_commit` (crate-internal) |

mod detector;
mod guard;
mod history;
mod print;
mod quarantine;
mod rule;
mod util;

pub use detector::{
    ApprovalDecision, BuildVerification, ChangeType, FileChange, get_interactive_approval,
    verify_build,
};
pub use guard::{
    CommitGuard, CommitSummary, CommitVerification, PendingCommit, PendingPush, PushGuard,
    StagedFile,
};
pub use history::{OperationHistory, OperationRecord, OperationType};
pub use print::{
    print_pending_commit, print_pending_push, print_restore_result, print_snapshot_list,
};
pub use quarantine::{
    FileSnapshot, RestoreResult, Snapshot, SnapshotIndexEntry, SnapshotManager, SnapshotTrigger,
};
pub use rule::ProtectionConfig;
