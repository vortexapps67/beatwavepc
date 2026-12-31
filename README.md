<div align="center">

<img src="BeatWave_Logo.png" alt="BeatWave PC Logo" width="128" />

# BeatWave PC

**Pure sound. Zero noise.**

A fast, ad-free desktop music player for Windows & Linux — built by **[VortexApps](https://vortexapps.vercel.app)** with Kotlin & Compose Multiplatform.

[![Release](https://img.shields.io/badge/version-V3.0.1-E5E7EB?style=flat-square&labelColor=121214)](https://github.com/arshhpersonal18/beatwave-pc/releases/tag/v3.0.1)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-4F9CF9?style=flat-square&labelColor=121214)](https://github.com/arshhpersonal18/beatwave-pc/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0-34C77B?style=flat-square&labelColor=121214)](LICENSE)
[![Website](https://img.shields.io/badge/website-beatwave.de5.net-2CB6B0?style=flat-square&labelColor=121214)](https://beatwave.de5.net)

[**Download**](#-download) · [**Features**](#-features) · [**Themes & Lyrics**](#-themes--lyrics-motion) · [**Build from Source**](#-build-from-source) · [**Support**](#-support-development)

</div>

---

## Overview

**BeatWave PC** brings an uninterrupted, privacy-first listening experience to your desktop. Stream from YouTube Music, Spotify playlists, Audius, and Live Radio — or play your local audio files — with zero ads, zero telemetry, and smooth hardware-accelerated motion.

---

## Download

| Platform | Package | Notes |
| :--- | :--- | :--- |
| **Windows (x64)** | [`beatwavepc-setup.exe`](https://github.com/arshhpersonal18/beatwave-pc/releases/download/v3.0.1/beatwavepc-setup.exe) | Per-user installer (`%LOCALAPPDATA%\BeatWave PC`), no admin required. Detects existing installs and offers **Update** or **Repair** while preserving your data. |

👉 **[All Releases on GitHub](https://github.com/arshhpersonal18/beatwave-pc/releases)**

---

## Features

- **Multi-Source Streaming**: YouTube Music, Spotify library sync, open-catalog **Audius**, and **Live Radio** (Radio Browser).
- **Synchronized Lyrics**: Real-time word & line-synced lyrics across multiple providers (LrcLib, Genius, YouTube, embedded tags) with offset control and translations.
- **5 Lyric Animation Styles**: Switch live between **Flow**, **Focus**, **Fisheye**, **Glow**, and **Classic** — with a floating Liquid Glass **Sync** pill featuring the looping BeatWave logo.
- **Looping 9-Bar Brand Motion**: Animated 9-bar BeatWave logo across the startup splash, sidebar, expanded player, welcome screen, and empty states.
- **Precision Playback**: Gapless playback, crossfade, AutoMix transitions, equalizer, spatial audio, speed control, and FFmpeg-powered decoding.
- **Personal Library & Local Audio**: Organize playlists, browse history, manage downloads, and play local FLAC, MP3, WAV, and M4A files.
- **Desktop Integration**: Discord Rich Presence (`Visit BeatWave`), Listen Together / Party Sync, Picture-in-Picture mini player, global shortcuts (`Ctrl+K` quick search), and theme-aware **About VortexApps** page.
- **Privacy First**: No ads, no tracking SDKs, and Windows-safe local credential storage.

---

## Themes & Lyrics Motion

Switch palettes live in **Settings → Appearance** — zero restart required:

| Theme | Look |
| :--- | :--- |
| **Graphite** *(default)* | Obsidian charcoal with crisp platinum accent |
| **Midnight** | Deep slate with cool blue accent |
| **Forest** | Dark pine with emerald accent |
| **Ocean** | Deep navy with teal accent |
| **Amber** | Warm charcoal with gold accent |

Also supports full **Light**, **Dark**, and **Pitch Black** modes, plus **Reduce Motion** and **Liquid Glass** toggles.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+K` | Quick Search from anywhere |
| `Space` | Play / Pause |
| `Esc` | Close expanded player or active modal |

---

## Build from Source

### Prerequisites
- **JDK 21** or newer
- **Windows 10/11 (x64)** or **Linux (x86_64)**
- **Inno Setup 6** *(optional, for building `beatwavepc-setup.exe`)*

### Run in Development
```powershell
.\gradlew.bat :desktopApp:run
```

### Build Distributable & Windows Installer
```powershell
# 1. Build the standalone app image
.\gradlew.bat :desktopApp:createDistributable "-Pbeatwave.version=3.0.1"

# 2. Package beatwavepc-setup.exe with Inno Setup 6
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" "packaging\windows\beatwavepc.iss"
```

The installer outputs to `dist\beatwavepc-setup.exe`.

---

## Support Development

<div align="center">

<img src="vortex_logo.png" alt="VortexApps Logo" width="72" />

**Crafted independently by VortexApps · Patna, India**

If BeatWave PC makes your listening better, you can support ongoing development via UPI:

<img src="Upi_support.png" alt="UPI QR Code" width="140" />

**UPI ID:** `akshanshsinha67@axl`

</div>

---

## Links

- **Website:** [beatwave.de5.net](https://beatwave.de5.net)
- **Studio:** [vortexapps.vercel.app](https://vortexapps.vercel.app)
- **Releases:** [github.com/arshhpersonal18/beatwave-pc/releases](https://github.com/arshhpersonal18/beatwave-pc/releases)

---

## License

BeatWave PC is open-source software licensed under the **GNU General Public License v3.0** ([GPL-3.0](LICENSE)).
