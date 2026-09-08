# Rust Media Server - Development Plan

## Project Overview

A media playback server built in Rust with a web-based frontend for selecting and controlling audio playback of podcasts, music, and other media stored on the host device.

---

## Architecture Overview

```
┌─────────────────┐         HTTP / WebSocket            ┌──────────────────┐
│                 │                                     │                  │
│   Frontend      │ ◄─────────────────────────────────► │    Backend       │
│  (React + TS)   │     REST API + Real-time control    │  (Rust / Actix)  │
│                 │                                     │                  │
└─────────────────┘                                     └────────┬─────────┘
                                                                │
                                                       ┌────────▼─────────┐
                                                       │                  │
                                                       │  Audio Playback  │
                                                       │   (CPAL / rodio) │
                                                       │                  │
                                                       └──────────────────┘
                                                                │
                                                       ┌────────▼─────────┐
                                                       │                  │
                                                       │    File System   │
                                                       │  Media Library   │
                                                       │                  │
                                                       └──────────────────┘
```

---

## Technology Stack

### Backend (Rust)
| Component | Technology | Purpose |
|-----------|------------|---------|
| Web Framework | **Actix-web** | HTTP server, REST API |
| Async Runtime | **Tokio** | Asynchronous operations |
| Audio Playback | **CPAL** (Cross-platform Audio Library) | Play audio through host devices |
| Device Management | **CPAL** / **PortAudio** | Enumerate and select audio devices |
| Media File Scanning | **mediainfo** or **id3** | Extract metadata from audio files |
| Authentication | **argon2** + **jsonwebtoken** (JWT) | 2FA token-based auth |
| Real-time Control | **WebSocket** (Actix websocket) | Live playback control |
| Config Management | **serde**, **toml** | Configuration file handling |
| Database | **SQLite** (via `rusqlite`) | Metadata cache, user management |

### Frontend (Web)
| Component | Technology | Purpose |
|-----------|------------|---------|
| Framework | **React 18+** with TypeScript | UI framework |
| Build Tool | **Vite** | Fast bundling |
| State Management | **Zustand** or **React Context** | Client-side state |
| HTTP Client | **Axios** | API communication |
| WebSocket | Native `WebSocket` API | Real-time playback control |
| Styling | **Tailwind CSS** | Responsive styling |
| Auth Flow | Custom 2FA component | TOTP token entry |
| Audio Player UI | Custom components | Play/pause, volume, device select |

---

## Feature Breakdown

### Backend Features

#### 1. Media Library Management
- Scan configured directories for audio files (MP3, FLAC, OGG, WAV, M4A)
- Extract and cache metadata: title, artist, album, duration, genre, artwork
- Maintain a searchable database of available media
- Incremental scanning on changes

#### 2. Audio Playback Engine
- Initialize CPAL for cross-platform audio device access
- Queue-based playback system
- Support for playlist management
- Playback states: idle, playing, paused, stopped

#### 3. Audio Device Management
- Enumerate all available audio output devices
- Select and switch active output device dynamically
- Display device capabilities (sample rate, channels)

#### 4. Volume Control
- Set/get volume levels (0% - 100%)
- Mute/unmute toggle
- Persist volume preference per session

#### 5. REST API
| Endpoint | Method | Description |
|----------|--------|-------------|
| `/api/auth/login` | POST | Validate 2FA token, return JWT |
| `/api/auth/verify-totp` | POST | Verify TOTP secret setup |
| `/api/media/library` | GET | List all available media |
| `/api/media/search?q=` | GET | Search media by title/artist |
| `/api/media/info/:id` | GET | Get metadata for a specific file |
| `/api/playback/play` | POST | Start playback of specified media |
| `/api/playback/pause` | POST | Pause current playback |
| `/api/playback/resume` | POST | Resume paused playback |
| `/api/playback/stop` | POST | Stop playback |
| `/api/playback/next` | POST | Skip to next in queue |
| `/api/playback/prev` | POST | Skip to previous in queue |
| `/api/playback/volume` | GET/PUT | Get/set volume level |
| `/api/playback/queue` | GET/POST/DELETE | Manage playback queue |
| `/api/devices` | GET | List available audio devices |
| `/api/devices/select` | POST | Select active audio device |
| `/ws/control` | WebSocket | Real-time playback control and status updates |

#### 6. Two-Factor Authentication
- User registration with TOTP secret generation
- QR code display for TOTP app setup (Google Authenticator, Authy)
- Login requires valid TOTP token
- JWT session management with configurable expiry
- Token refresh mechanism

#### 7. Configuration
- TOML configuration file at `~/.config/rust-server/config.toml`
- Configurable media scan directories
- Configurable listen address and port
- Admin user setup

---

### Frontend Features

#### 1. Authentication Screen
- Clean login page with TOTP input field
- Registration flow with QR code for TOTP setup
- Session persistence via JWT storage
- Auto-redirect to login on expiry

#### 2. Media Browser
- Browsable library of media (albums, artists, playlists)
- Search bar with real-time filtering
- Grid/list view toggle
- Click to add to queue or play immediately
- Album artwork display where available

#### 3. Playback Controls
- **Now Playing** panel: current track info, album art, progress bar
- Transport controls: play, pause, stop, next, previous
- Volume slider with mute button
- Queue management: reorder, remove items
- Device selector dropdown

#### 4. Device Selection
- Dropdown showing all available audio devices
- Real-time update when devices change
- Current device indicator

#### 5. Responsive Design
- Desktop-first with mobile-friendly layout
- Touch-friendly controls for mobile access

---

## Project Structure

### Backend (`server/`)

```
rust-server/
├── Cargo.toml
├── config/
│   └── config.toml                  # Production configuration file
├── rust-server/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs                  # Entry point, CLI/config loading
│   │   ├── config.rs                # Configuration parsing
│   │   ├── error.rs                 # Error types & handlers
│   │   ├── auth/
│   │   │   ├── mod.rs               # Auth module entry
│   │   │   ├── totp.rs              # TOTP generation & verification state
│   │   │   └── jwt.rs               # JWT token management state
│   │   ├── media/
│   │   │   ├── mod.rs               # Media module entry
│   │   │   ├── scanner.rs           # Directory scanning & metadata extraction
│   │   │   ├── models.rs            # Media item, playlist structs
│   │   │   └── database.rs          # SQLite metadata caching
│   │   ├── playback/
│   │   │   ├── mod.rs               # Playback module entry
│   │   │   ├── engine.rs            # CPAL audio playback engine state
│   │   │   └── queue.rs             # Queue management
│   │   ├── api/
│   │   │   ├── mod.rs               # API routes assembly
│   │   │   ├── auth_routes.rs       # Login, verify endpoints (stubs)
│   │   │   ├── media_routes.rs      # Media library endpoints (stubs)
│   │   │   ├── playback_routes.rs   # Playback control endpoints (stubs)
│   │   │   └── device_routes.rs     # Device management endpoints (stubs)
│   │   ├── ws/
│   │   │   ├── mod.rs               # WebSocket handler stub
│   │   │   └── connection.rs        # WebSocket session state
│   │   └── tests/                   # Integration test files
├── frontend/                        # React SPA (served by backend in production)
│   ├── package.json
│   ├── vite.config.ts
│   ├── tsconfig.json
│   └── src/
│       ├── main.tsx                 # Entry point
│       ├── App.tsx                  # Root component
│       ├── auth/
│       │   ├── Login.tsx            # Login screen
│       │   └── Register.tsx         # Registration with QR
│       ├── media/
│       │   ├── Library.tsx          # Media browser
│       │   ├── Search.tsx           # Search component
│       │   └── Queue.tsx            # Queue management
│       ├── playback/
│       │   ├── Player.tsx           # Now playing panel
│       │   ├── Controls.tsx         # Transport controls
│       │   └── VolumeSlider.tsx     # Volume control
│       ├── devices/
│       │   └── DeviceSelector.tsx   # Audio device dropdown
│       ├── store/
│       │   ├── authStore.ts         # Auth state
│       │   └── playerStore.ts       # Player state & controls
│       ├── api/
│       │   └── client.ts            # Axios instance, interceptors
│       └── ws/
│           └── socket.ts            # WebSocket connection manager
├── tests/                           # Integration tests
│   ├── auth_test.rs
│   ├── media_test.rs
│   └── playback_test.rs
└── docs/
│   ├── Task.md                      # List of the tasks to accomplish
    └── Plan.md                      # This file
```

---

## Configuration Example

```toml
# config.toml

[server]
host = "0.0.0.0"
port = 8080
# Serve frontend from this path (empty = disable SPA serving)
frontend_path = ""

[media]
scan_directories = ["/home/user/Music", "/home/user/Podcasts"]
# Rescan interval in minutes (0 = only on startup)
rescan_interval_minutes = 0

[auth]
# JWT token expiry in hours
jwt_expiry_hours = 24
# Refresh token expiry in hours
refresh_expiry_hours = 168   # 7 days

[logging]
level = "info"  # debug, info, warn, error
```

---

## Security Considerations

1. **Two-Factor Authentication**: All API endpoints require a valid JWT obtained via TOTP login
2. **HTTPS**: Enable TLS for production deployments (reverse proxy recommended)
3. **CORS**: Restrict frontend origins to authorized domains
4. **File Path Validation**: Prevent directory traversal when serving media files
5. **Rate Limiting**: Apply rate limits on auth endpoints to prevent brute force

---

## Future Enhancements

- [ ] Streaming support (serve audio files remotely for local device playback)
- [ ] Multi-user support with per-user playlists and queue
- [ ] Spotify/Apple Music integration via APIs
- [ ] Background play for mobile browsers
- [ ] Shuffle/repeat modes
- [ ] Equalizer/bass boost controls
- [ ] Notification support (display track info in system tray)
- [ ] Podcast subscription via RSS feeds
- [ ] Sleep timer feature
