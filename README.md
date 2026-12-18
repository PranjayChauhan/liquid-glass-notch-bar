# Liquid Glass Notch Taskbar

A custom top-docked **Windows 11 taskbar + macOS Dynamic Island-inspired floating notch** built with **Tauri v2 (Rust + Win32/WinRT)**, **React**, **TypeScript**, **Tailwind CSS v4**, and **Motion**.

![Desktop Bar & Music Peek](assets/screenshots/desktop-peek.jpg)

## Features

- **Connected Top Taskbar with Curved Center Scoop**
  - Exact 1:1 Windows 11 top work-area reservation (`40px` physical at 125% DPI) with `DWMWA_EXTENDED_FRAME_BOUNDS` window snapping.
  - Imports your real Windows 11 pinned apps in `Taskband\Favorites` order (`.lnk` & Microsoft Store AUMIDs), mirrored evenly across left and right wings, plus unpinned running apps on the outer right.
  - Adaptive Light & Smoked Dark Liquid Glass themes synced to your Windows theme and accent color.

- **Dynamic Center Notch (Rest, Auto-Peek & Expanded Cards)**
  - **Rest Mode:** Minimalist rolling clock, 3-bar Wi-Fi signal icon, and battery icon.
  - **Music Auto-Peek & Player:** Live Windows SMTC media detection with album art, dominant-color glow, breathing equalizer, and transport controls.
  - **Vibe Coding Hub:** Automatically discovers installed desktop & CLI AI coding agents on your machine (Antigravity, Claude Code, OpenCode, Codex, T3 Code, Hermes, Gemini, Kilo Code, Factory Droid, Pi Agent, Cursor, Windsurf, Aider, Goose) with real extracted app icons / brand logos, live activity tracking, and click-to-focus or launch.
  - **Quick Tools:** Wi-Fi, Bluetooth, capsule volume slider, battery status, mic mute, emoji picker, and tray/glass settings.

| Music Player | Vibe Coding Agents | Quick Tools |
| :---: | :---: | :---: |
| ![Music Player](assets/screenshots/music-player.jpg) | ![Vibe Coding](assets/screenshots/vibe-coding.jpg) | ![Quick Tools](assets/screenshots/quick-tools.jpg) |

## Tech Stack

- **Desktop & Win32/WinRT Backend:** Rust, Tauri v2, `windows` crate (`EnumWindows`, `IShellItemImageFactory`, `SPI_SETWORKAREA`, Windows Media Session / SMTC, WLAN/Battery/Audio APIs)
- **Frontend:** React 19, TypeScript, Tailwind CSS v4, Motion, Embla Carousel, Frimousse, Lucide Icons

## Getting Started

### Prerequisites
- Windows 11
- Node.js 20+ & npm
- Rust toolchain (`cargo`)

### Development & Build

```bash
# Install frontend dependencies
npm install

# Run frontend & Rust tests
npm test
cd src-tauri && cargo test && cd ..

# Build optimized release binary
npx tauri build --no-bundle

# Launch detached on your desktop
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/run-notch-bar.ps1
```

To restore the native Windows taskbar at any time, right-click the tray icon and choose **Restore Native Taskbar & Quit**, or run:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/restore-taskbar.ps1
```
