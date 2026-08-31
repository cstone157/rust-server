//! Audio playback engine.
//!
//! Provides the core playback functionality using CPAL for cross-platform
//! audio device access.

mod engine;
mod queue;

pub use engine::*;
pub use queue::*;
