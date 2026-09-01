//! Playback engine using CPAL for audio output.

use std::path::PathBuf;
use std::sync::Mutex;

/// The current state of the audio player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerState {
    /// No track is loaded or playback is stopped.
    Idle,
    /// Audio is paused at a position.
    Paused,
    /// Audio is currently playing.
    Playing,
}

/// Shared playback state (player + queue) passed to handlers.
pub struct PlaybackState {
    pub player: Mutex<Player>,
    pub queue: Mutex<super::queue::PlaybackQueue>,
}

/// Manages the active audio track being played.
pub struct Player {
    pub current_track: Option<PathBuf>,
    pub state: PlayerState,
}

impl Player {
    /// Create a new idle player.
    pub fn new() -> Self {
        Self {
            current_track: None,
            state: PlayerState::Idle,
        }
    }
}

impl PlaybackState {
    /// Create new playback state with idle player and empty queue.
    pub fn new() -> Self {
        Self {
            player: Mutex::new(Player::new()),
            queue: Mutex::new(super::queue::PlaybackQueue::new()),
        }
    }
}
