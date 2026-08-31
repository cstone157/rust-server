//! Playback engine using CPAL for audio output.

use std::path::PathBuf;

/// Current playback state.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackState {
    Idle,
    Playing,
    Paused,
}

/// Manages the active audio track being played.
pub struct Player {
    pub current_track: Option<PathBuf>,
    pub state: PlaybackState,
}

impl Player {
    /// Create a new idle player.
    pub fn new() -> Self {
        Self {
            current_track: None,
            state: PlaybackState::Idle,
        }
    }
}
