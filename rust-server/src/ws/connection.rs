//! WebSocket handler stub for future real-time playback control.
//!
//! Full implementation will use actix-web-actors with proper lifecycle management.

/// Represents the state of a WebSocket connection.
pub struct WsSession;

impl WsSession {
    /// Create a new WebSocket session manager.
    pub fn new() -> Self {
        Self
    }

    /// Check if the session is active.
    pub fn is_active(&self) -> bool {
        true
    }
}
