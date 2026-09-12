# Rust Media Server - Task List

## Implementation Phases

### Phase 1: Foundation & Core Infrastructure (~1 week)
**Goal**: Project setup, configuration, basic API skeleton

- [X] Initialize Rust project with Cargo (`cargo init`)
- [ ] Set up `Cargo.toml` dependencies (actix-web, tokio, cpal, serde)
- [X] Implement configuration system (TOML parsing)
- [X] Create directory structure and module organization
- [X] Set up error handling conventions
- [X] Configure SQLite database schema (users, media metadata)
- [X] Scaffold Actix-web server with basic route structure

### Phase 2: Two-Factor Authentication (~1 week)
**Goal**: Secure user registration and login flow

- [X] Implement TOTP generation (`otpauth` crate)
- [X] Generate QR codes for TOTP app setup
- [X] Implement TOTP token verification
- [X] Build JWT token creation, validation, refresh
- [X] Create auth middleware for protected routes
- [X] Register endpoints: `/api/auth/verify-totp`, `/api/auth/login`
Note: Both `/api/auth/verify-totp` and `/api/auth/login` are fully implemented in `rust-server/src/api/auth_routes.rs`. The code compiles successfully.

### Phase 3: Media Library (~1.5 weeks)
**Goal**: Scan and index local media files

- [ X] Implement directory scanner with recursive file discovery
- [ ] Filter supported formats (mp3, flac, ogg, wav, m4a)
- [ ] Extract metadata using `mediainfo` or format-specific parsers
- [ ] Cache metadata in SQLite with incremental updates
- [ ] Build media listing and search API endpoints
- [ ] Implement media info endpoint by ID

### Phase 4: Audio Playback Engine (~1.5 weeks)
**Goal**: Play audio through host devices

- [ ] Integrate CPAL for device enumeration
- [ ] Implement device list API endpoint
- [ ] Build playback engine with stream output
- [ ] Implement play/pause/stop/resume controls
- [ ] Add queue management (add, remove, reorder)
- [ ] Build queue API endpoints
- [ ] Implement WebSocket broadcast of playback state

### Phase 5: Device & Volume Control (~1 week)
**Goal**: Allow user to select device and adjust volume

- [ ] Implement device selection endpoint
- [ ] Handle device switch gracefully (stop current, reopen stream)
- [ ] Build volume control API endpoint
- [ ] Support real-time volume adjustment during playback
- [ ] Persist volume level across sessions

### Phase 6: Frontend - Authentication (~1 week)
**Goal**: React app with login/register flow

- [ ] Initialize React + TypeScript project with Vite
- [ ] Set up Tailwind CSS and basic layout
- [ ] Build Login component with TOTP input
- [ ] Build Registration component with QR code display
- [ ] Implement JWT storage and HTTP interceptor for auth header
- [ ] Add route guards for protected routes

### Phase 7: Frontend - Media Browser & Player (~2 weeks)
**Goal**: Full UI for browsing, selecting, and controlling playback

- [ ] Build Library page with grid/list views
- [ ] Implement Search component with debounced input
- [ ] Build Now Playing panel (track info, artwork, progress)
- [ ] Build Playback controls (transport, queue display)
- [ ] Build Volume slider and Device selector components
- [ ] Implement Zustand/Context stores for state management
- [ ] Connect WebSocket for real-time playback updates

### Phase 8: Polish & Integration (~1 week)
**Goal**: Testing, bug fixes, production readiness

- [ ] End-to-end testing of full user flows
- [ ] Cross-platform audio testing (Linux ALSA/PulseAudio, Windows WASAPI, macOS CoreAudio)
- [ ] Optimize metadata scanning performance
- [ ] Add progress tracking for long-running scans
- [ ] Implement graceful shutdown handling
- [ ] Frontend: responsive design testing
- [ ] Documentation: API docs, setup instructions
- [ ] Packaging: create installable binary