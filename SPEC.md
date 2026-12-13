# BeatWave PC — Rust Port Specification

## Project Overview

**Goal:** Complete feature parity with the Kotlin/Compose Desktop BeatWave PC app, rewritten in Rust for performance.

**Current State:** `beatwave-rs` exists with basic foundation:
- Iced GUI (sidebar, tabs: Home, Search, Library, Now Playing, Equalizer, Queue, Settings)
- Rodio + Symphonia audio engine with 10-band biquad EQ
- Local library scanning (lofty metadata)
- Online search via Saavn API
- Lyrics via LrcLib + embedded
- Discord RPC (basic)
- Theme system

**Target Features (from Kotlin app):**

---

## Phase 1: Core Streaming Backend (YouTube Music / InnerTube)

### 1.1 InnerTube Client Implementation
- [ ] YouTube client profiles (ANDROID, ANDROID_MUSIC, WEB_REMIX, WEB, TVHTML5, IOS)
- [ ] InnerTube API requests (player, next, browse)
- [ ] Visitor data & cookie management
- [ ] Player config caching (remote + local preprocessed EJS)
- [ ] Cipher solving (JavaScript player decryption) — *Major*
- [ ] PoToken/BotGuard integration for age-restricted content — *Major*
- [ ] Stream URL extraction with signature deciphering
- [ ] Multiple quality tiers (opus 160/256/320, aac, mp3)
- [ ] Client-specific headers (Origin, Referer, User-Agent)
- [ ] Range request optimization per client

### 1.2 NewPipe Fallback Extractor
- [ ] Watch page HTML parsing
- [ ] Player JavaScript extraction & execution (QuickJS/WASM)
- [ ] Stream manifest parsing
- [ ] Age-restricted / geo-blocked handling

### 1.3 Stream Resolver & Caching
- [ ] Probe streams before playback (HEAD request)
- [ ] Concurrent download with resume
- [ ] Local file cache with TTL/size limits
- [ ] Decode-ahead / prefetch next track
- [ ] Media source switching (local ↔ online)

---

## Phase 2: Automix / Smart Transitions

### 2.1 Native Audio Analyzer (Port C++)
- [ ] Energy curves (RMS, low/mid/high bands)
- [ ] Phrase boundary detection
- [ ] Tempo analysis (BPM, beats, downbeats, phase-locked tracking)
- [ ] Key detection (chroma + DSP heuristic)
- [ ] Vocal activity mask (spectral)
- [ ] Mix-in / mix-out cue points
- [ ] Loudness (LUFS-approx), peak, dynamic range
- [ ] Pickup time, audible start, intro/outro boundaries

### 2.2 ONNX Model Inference
- [ ] `vocals_umxhq_int8.onnx` — Vocal separation (Open-Unmix)
- [ ] `beat_this_int8.onnx` — Beat tracking (Beat This)
- [ ] ORT (onnxruntime) integration
- [ ] Pre/post-processing (mel spectrograms, resampling)

### 2.3 Transition Planner (Port Kotlin)
- [ ] TransitionTier assessment (GAPLESS, BEATMATCHED, FILTER, STANDARD)
- [ ] Phrase-switch planning (WSOLA-style)
- [ ] Adaptive overlap (energy, key, vocal awareness)
- [ ] Vocal clash detection & rerouting
- [ ] Bass swap fraction optimization
- [ ] Filter transition variants (SWEEP, BASS_HANDOFF, ECHO_RIDE)
- [ ] Echo tail planning
- [ ] Phase lock for tempo-matched pairs
- [ ] Advanced Automix (speed-ups, whole-bar alignment)

### 2.4 Crossfade Engine (Dual-Deck)
- [ ] Two independent audio sources
- [ ] Equal-power gain curves (sin/cos)
- [ ] Bass swap (low-end handoff)
- [ ] Filter sweeps (low-pass/high-pass complementary)
- [ ] Echo ride (delay + feedback on outgoing)
- [ ] Tempo stretching (WSOLA / rubberband)
- [ ] Phase-locked beat sync

---

## Phase 3: Advanced Lyrics

### 3.1 Providers
- [ ] LrcLib (synced + plain)
- [ ] Genius (web scraping / API)
- [ ] YouTube timed lyrics (from InnerTube)
- [ ] Musixmatch
- [ ] KuGou / QQ Music
- [ ] Megalobiz
- [ ] Pax Senix
- [ ] LyricsPlus
- [ ] Embedded (ID3 SYLT, USLT, TTML)

### 3.2 Features
- [ ] Syllable-level highlighting
- [ ] Word-by-word alignment
- [ ] Translation support (multiple languages)
- [ ] Romanization
- [ ] Provider fallback chain
- [ ] Lyrics search by metadata + duration

---

## Phase 4: Windows Native Integration

### 4.1 Custom Window Chrome
- [ ] Frameless window with custom titlebar
- [ ] DWM blur behind (mica/acrylic)
- [ ] Window controls (min/max/close) with hover states
- [ ] Drag regions / resize edges
- [ ] Snap layouts support

### 4.2 SMTC (System Media Transport Controls)
- [ ] Media session registration
- [ ] Playback controls (play/pause/next/prev/seek)
- [ ] Metadata (title, artist, album, artwork)
- [ ] Timeline & position updates
- [ ] Auto-repeat / shuffle state

### 4.3 Taskbar Integration
- [ ] Thumbnail toolbars (media controls)
- [ ] Progress state in taskbar button
- [ ] Jump list (recent tracks, playlists)

### 4.4 System Tray
- [ ] Minimize to tray
- [ ] Context menu (play/pause, next, prev, show, quit)
- [ ] Tooltip with current track

---

## Phase 5: Spatial Audio

### 5.1 Binaural Rendering
- [ ] HRTF convolution (SOFA/HRTF datasets)
- [ ] Head tracking (optional: webcam/IMU)
- [ ] Room simulation (early reflections + late reverb)
- [ ] Headphone EQ correction profiles

### 5.2 UI
- [ ] Spatial audio dialog (enable/disable, profile select)
- [ ] Head orientation visualization

---

## Phase 6: Canvas / Video Backgrounds

### 6.1 Spotify Canvas
- [ ] Canvas metadata fetching
- [ ] Video playback (looping, muted)
- [ ] Backdrop blur behind video

### 6.2 YouTube Music Videos
- [ ] Music video playback (picture-in-picture)
- [ ] Seamless audio/video sync

---

## Phase 7: Download Manager

### 7.1 Features
- [ ] Queue with priority
- [ ] Pause/resume/cancel
- [ ] Progress notifications
- [ ] Quality selection
- [ ] Batch download (playlist/album)
- [ ] Background downloads
- [ ] Completion handling (add to library)

---

## Phase 8: Listen Together / Party Sync

### 8.1 WebSocket Protocol
- [ ] Server connection (bitchord-jam)
- [ ] Party state sync (queue, position, playback rate)
- [ ] Invite codes / join flow
- [ ] Host migration
- [ ] Latency compensation

---

## Phase 9: Additional Features

### 9.1 Scrobbling
- [ ] Last.fm
- [ ] ListenBrainz
- [ ] Now playing updates

### 9.2 Search History
- [ ] Local persistence
- [ ] Suggestions

### 9.3 Local Music Watcher
- [ ] File system monitoring (notify)
- [ ] Auto-rescan on changes

### 9.4 Update Checker
- [ ] GitHub releases API
- [ ] In-app update notification
- [ ] Auto-download installer

### 9.5 Settings Expansion
- [ ] Audio output device selection (per-device)
- [ ] Crossfade mode (Standard / Smart / Off)
- [ ] Automix performance mode
- [ ] Lyrics provider priority
- [ ] Translation language
- [ ] Theme variants
- [ ] Keyboard shortcuts customization
- [ ] Proxy / network settings

---

## Technical Architecture

### Audio Engine (Rust-native)
```
┌─────────────────────────────────────────────────────────┐
│                   AudioEngine                           │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────┐  │
│  │  Deck A     │  │  Deck B     │  │  Crossfade      │  │
│  │  (Source)   │  │  (Source)   │  │  Controller     │  │
│  │             │  │             │  │                 │  │
│  │ - Decoder   │  │ - Decoder   │  │ - Gain curves   │  │
│  │ - EQ (biquad)       │ - EQ        │  │ - Bass swap   │  │
│  │ - Speed     │  │ - Speed     │  │ - Filter sweep  │  │
│  │ - Seek      │  │ - Seek      │  │ - Echo          │  │
│  └──────┬──────┘  └──────┬──────┘  │ - Tempo stretch │  │
│         │                │         └────────┬────────┘  │
│         └────────────────┼──────────────────┘           │
│                          ▼                                │
│              ┌─────────────────────┐                     │
│              │   Output Stream     │                     │
│              │   (cpal / rodio)    │                     │
│              └─────────────────────┘                     │
└─────────────────────────────────────────────────────────┘
```

### Data Flow
```
User Action → App State → Commands → Audio Engine → Playback
     ↑                                              │
     └──────── UI Updates ← Snapshots ←────────────┘
```

### Crates Structure
```
beatwave-rs/
├── beatwave-core/          # Core types, traits, errors
├── beatwave-audio/         # Audio engine, DSP, crossfade
├── beatwave-analyzer/      # Native analyzer (C++ → Rust) + ONNX
├── beatwave-stream/        # YouTube/InnerTube, caching
├── beatwave-lyrics/        # Lyrics providers, parsing
├── beatwave-library/       # Local library, playlists, metadata
├── beatwave-discord/       # Discord RPC
├── beatwave-windows/       # SMTC, tray, custom chrome
├── beatwave-spatial/       # Spatial audio
├── beatwave-canvas/        # Video backgrounds
├── beatwave-download/      # Download manager
├── beatwave-party/         # Listen Together
├── beatwave-ui/            # Iced UI components, theme
└── beatwave-app/           # Main application, wiring
```

---

## Implementation Priority

### Immediate (Weeks 1-4)
1. **InnerTube streaming** — Core playback capability
2. **Crossfade engine** — Dual-deck with equal-power curves
3. **Native analyzer (Rust port)** — DSP-only features first
4. **Basic SMTC** — Windows media controls

### Short-term (Weeks 5-8)
5. **ONNX inference** — Vocal separation + beat tracking
6. **Full TransitionPlanner port** — Smart Automix
7. **Advanced lyrics providers** — Genius, YouTube, translation
8. **Custom window chrome** — Native Windows feel

### Medium-term (Weeks 9-16)
9. **Spatial audio** — HRTF + head tracking
10. **Canvas/video backgrounds**
11. **Download manager**
12. **Party sync / Listen Together**
13. **Scrobbling, update checker, watcher**

---

## Dependences to Add

```toml
# Core
tokio = { version = "1", features = ["rt-multi-thread", "sync", "fs", "time", "net"] }
reqwest = { version = "0.12", features = ["json", "rustls-tls", "stream", "cookies", "gzip"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
anyhow = "1"
tracing = { version = "0.1", features = ["std"] }
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }

# Audio
rodio = { version = "0.20", default-features = false, features = ["symphonia-all", "cpal"] }
symphonia = { version = "0.5", features = ["vorbis", "opus", "flac", "mp3", "aac", "wav", "iso-mp4"] }
rubato = "0.15"  # Resampling / tempo stretch
cpal = { version = "0.15", features = ["jack"] }

# ONNX
ort = { version = "2", features = ["load-dynamic"] }  # onnxruntime

# Windows
windows = { version = "0.58", features = [
    "Win32_Foundation", "Win32_UI_WindowsAndMessaging",
    "Win32_UI_Shell", "Win32_Media_Audio",
    "Win32_Graphics_Dwm", "Win32_System_Com",
    "Win32_UI_Controls", "Win32_System_Ole"
] }
windows-result = "0.58"

# GUI
iced = { version = "0.13", features = ["tokio", "image", "advanced", "wgpu"] }
image = { version = "0.25", features = ["png", "jpeg", "gif", "webp"] }

# Metadata
lofty = "0.22"
id3 = "0.6"  # For SYLT/USLT lyrics

# Lyrics
reqwest = { version = "0.12", features = ["json", "rustls-tls", "stream", "cookies"] }
scraper = "0.18"  # HTML parsing for Genius

# Crypto / PoToken
rsa = "0.9"
sha2 = "0.10"
aes = "0.8"
quick-js = "0.3"  # Or use wasmtime for JS execution

# File watching
notify = { version = "6", features = ["tokio"] }

# Config
dirs = "6"
config = "0.14"  # Or figment
```

---

## Licensing Notes

- Original Kotlin app: GPL-3.0
- Orchard (Automix source): AGPL-3.0
- This Rust port: GPL-3.0 (compatible with both)
- ONNX models: Verify licenses (Open-Unmix, Beat This)
- InnerTubeX: Apache-2.0
- NewPipe: GPL-3.0

---

## Milestone Tracking

| Milestone | Target | Status |
|-----------|--------|--------|
| M1: InnerTube streaming works | Week 2 | 🔄 |
| M2: Crossfade engine complete | Week 3 | ⏳ |
| M3: Native analyzer (DSP) ported | Week 4 | ⏳ |
| M4: ONNX models running | Week 6 | ⏳ |
| M5: Full Automix parity | Week 8 | ⏳ |
| M6: Windows native integration | Week 10 | ⏳ |
| M7: All lyrics providers | Week 12 | ⏳ |
| M8: Spatial audio | Week 14 | ⏳ |
| M9: Canvas/video | Week 16 | ⏳ |
| M10: Feature complete | Week 20 | ⏳ |

---

## Next Steps

1. Set up crate workspace structure
2. Implement InnerTube client (start with WEB_REMIX)
3. Build stream resolver with caching
4. Integrate with audio engine
5. Port native analyzer to Rust