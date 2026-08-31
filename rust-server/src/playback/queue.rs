//! Queue management for playback items.

use std::path::PathBuf;

/// A simple FIFO queue of audio files to play.
pub struct PlaybackQueue {
    items: Vec<PathBuf>,
}

impl PlaybackQueue {
    /// Create a new empty queue.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Add a file to the end of the queue.
    pub fn add(&mut self, path: PathBuf) {
        self.items.push(path);
    }

    /// Remove and return the next track, if any.
    pub fn pop(&mut self) -> Option<PathBuf> {
        self.items.pop()
    }

    /// Check if the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Get the number of items in the queue.
    pub fn len(&self) -> usize {
        self.items.len()
    }
}
