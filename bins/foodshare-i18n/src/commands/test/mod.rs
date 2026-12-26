//! Test commands - test translation system components
//!
//! Split by concern into a `test/` directory (the original `test.rs` was
//! 597 lines):
//!
//! - `fetch.rs` — translation fetch test (`run`): BFF endpoint, direct
//!   endpoint, `ETag` caching and delta sync.
//! - `llm.rs` — LLM translation test (`run_llm`).
//! - `posts.rs` — posts translation test (`run_posts`).

pub mod fetch;
pub mod llm;
pub mod posts;

pub use fetch::run;
pub use llm::run_llm;
pub use posts::run_posts;
